---
title: Actors
description: "Detailed reference for writing Nushell actors that react to frames, manage state, and emit new events"
sidebar:
  order: 3
---



cross.stream actors use [Nushell](https://www.nushell.sh)
[closures](https://www.nushell.sh/lang-guide/chapters/types/basic_types/closure.html)
to process and act on incoming frames as they are appended to the store.

```nushell
{
  run: {|frame, state|
    if $frame.topic == "ping" {
      {out: {reply: "pong"}, next: $state}
    } else {
      {next: $state}
    }
  }
}
```

The actor closure receives each new frame and the current state value. It returns a record that controls output and state:

- `{out: value, next: state}`, emit `value`, continue with new `state`
- `{next: state}`, no output, continue with new `state`
- `{out: value}`, emit `value`, then self-terminate
- `null` / nothing, self-terminate, no output

The `out` value must be a record. It is stored as the output frame's metadata,
alongside `actor_id` and `frame_id`. The output frame is appended to
`<actor-name>.out` by default. The closure can also explicitly append frames
using the `.append` command.

## Registering

To register an actor, append a registration script with the topic
`xs.actor.<name>.create`. The script must return a record that configures the
actor's behavior:

```nushell
r###'{
  # Required: Actor closure (frame, state) -> {out?, next?}
  run: {|frame, state|
    if $frame.topic == "ping" {
      {out: {reply: "pong"}, next: $state}
    } else {
      {next: $state}
    }
  }

  # Optional: Where to start processing from
  # "new" (default), "first", or scru128 ID
  start: "new"

  # Optional: Heartbeat interval in ms
  pulse: 1000

  # Optional: a topic filter (see Read Options). Omit to receive every
  # frame. The actor's own lifecycle frames and synthetic xs.pulse /
  # xs.threshold are always delivered regardless of the filter.
  topics: ["ping"]

  # Optional: Control output frame behavior
  return_options: {
    suffix: ".response" # Output topic suffix
    ttl: "last:1" # Keep only most recent frame
  }
}'### | .append xs.actor.echo.create
```

The `run` closure must accept **exactly two positional arguments**: the incoming
frame and the current state value.

The registration script is stored in CAS and evaluated to obtain the actor's
configuration.

Upon a successful start the actor appends an `xs.actor.<name>.active` frame
with metadata:

- `actor_id`, the ID of the actor instance (the `create` frame's id)
- `start`, the start configuration: `"new"`, `"first"`, or `{"after": "<frame-id>"}`

### Configuration Record Fields

| Field            | Description                                                                |
| ---------------- | -------------------------------------------------------------------------- |
| `run`            | Required actor closure `{\|frame, state\| -> {out?, next?}}`              |
| `initial`        | Initial state value (default: null, or the closure param default)          |
| `start`          | Where to start: "new" (default), "first", or scru128 ID (see [Read Options](../read-options/#where-to-start)) |
| `pulse`          | Heartbeat interval in ms (see [Read Options](../read-options/#following-live)) |
| `topics`         | Topic filter: list of strings or one comma-separated string (see [Read Options](../read-options/#filtering-by-topic)) |
| `return_options` | Controls output frames: see Return Options                                 |

#### Return Options

The `return_options` field controls how return values are handled:

- `suffix`: String appended to actor's name for output topic (default: ".out")
- `ttl`: Time-to-live for output frames (default: "forever")
  - `"forever"`: Never expire
  - `"ephemeral"`: Not stored; only active subscribers receive it
  - `"time:<milliseconds>"`: Expire after duration
  - `"last:<n>"`: Keep only N most recent frames
- `target`: Storage target for output values
  - Default (omitted): `out` must be a record; stored as frame metadata
  - `"cas"`: `out` is stored in CAS; any type is accepted including binary

#### Modules

Actors can use modules registered via `xs.module.<name>` topics. An actor sees
the modules as they existed when it was registered. See
[Module Topics](../topics/#module-topics) for details.

```nushell
r###'{
  run: {|frame, state|
    use my-math
    {out: {result: (my-math double 8)}, next: $state}
  }
}'### | .append xs.actor.processor.create
```

## State

Actors thread state explicitly through the `next` key in the return record. The
second closure parameter receives the current state, and `next` sets the state
for the next invocation:

```nushell
r#'{
  run: {|frame, state|
    let count = $state + 1
    {out: {count: $count}, next: $count}
  }
  initial: 0
}'# | .append xs.actor.counter.create
```

The initial state is resolved in order:

1. The `initial` field in the config record
2. The default value on the closure's second parameter (e.g. `state = 0`)
3. `null` if neither is provided

## Output

Actors can produce output in two ways:

1. **Return Values**: The `out` record is stored as frame metadata and
   appended to the actor's output topic (`<actor-name>.out` by default unless
   modified by `return_options.suffix`).

```nushell
{|frame, state|
  if $frame.topic == "ping" {
    {out: {reply: "pong"}, next: $state}
  } else {
    {next: $state}
  }
}
```

2. **Explicit Appends**: Use the `.append` command to create frames on any topic.

```nushell
{|frame, state|
  if $frame.topic == "ping" {
    "pong" | .append response.topic --meta { "type": "response" }
    "logged" | .append audit.topic
    {next: $state}
  } else {
    {next: $state}
  }
}
```

> [!NOTE]
> **Keep actors quick**
>
> Actors are short-lived choke points, like actors in an async framework: they
> apply business logic serially, one frame at a time, in order, and should finish
> in a few milliseconds. Each step mints the state of things as of that point in
> the stream, and since only one instance of an actor runs at a time, there is no
> race in applying that logic.
>
> A step's `.append` calls are held until the closure returns, then written
> together with its `out` frame in a single commit. A reader sees all of them or
> none, and no other writer's frames land between them. If the closure errors,
> none are written. `--ttl ephemeral` frames are held too (they are broadcast,
> not stored), so an actor cannot report progress mid-step.
>
> For long work, such as a slow external call, use a
> [service](../services/) that follows the stream. Its appends land
> immediately, and `generate` carries state from one frame to the next:
>
> ```nushell
> {
>   run: {||
>     .cat --follow --new --topic job.start
>     | generate {|frame, n = 0|
>         $"job ($n + 1): working" | .append job.progress --ttl ephemeral
>         # ... long-running work, appending progress as it goes ...
>         $"job ($n + 1): done" | .append job.result
>         {next: ($n + 1)}
>       }
>     | ignore
>   }
> }
> ```

All output frames automatically include:

- `actor_id`: ID of the actor that created the frame
- `frame_id`: ID of the frame that triggered the actor
- Frames with `meta.actor_id` equal to the actor's ID are ignored to avoid
  reacting to the actor's own output.

## Built-in Store Commands

Inside the closure an actor has the same store helper commands as actions and
services:

- `.append`, append a new frame (merged with `actor_id` and `frame_id`).
- `.cat`, read frames from the store.
- `.last`, fetch the most recent frame(s), optionally filtered by topic.
- `.cas`, read content from CAS by hash.
- `.cas-post`, write content to CAS and return its hash.
- `.get`, retrieve a frame by ID.
- `.remove`, delete a frame from the stream.
- `.import`, insert a frame verbatim, preserving its ID.

## Lifecycle

Actors share the unified lifecycle vocabulary documented in the
[lifecycle reference](../lifecycle/). In summary:

| User input | Runtime ack on success | Runtime ack on failure |
| --- | --- | --- |
| `xs.actor.<name>.create` | `xs.actor.<name>.active` | `xs.actor.<name>.invalid` |
| `xs.actor.<name>.term` | `xs.actor.<name>.fin.term` |, |

Plus the runtime emits:

- `xs.actor.<name>.fin.ok` when the actor self-terminates (returns no `next`).
- `xs.actor.<name>.fin.error` on a runtime crash, or when the actor fell
  behind the live stream (its read ended with
  [`xs.lagged`](../read-options/#what-a-follow-delivers)).
- `xs.actor.<name>.replaced` when a newer `xs.actor.<name>.create` displaces it.

See the [lifecycle reference](../lifecycle/) for the full event list, the
compaction algorithm, and the invariants the dispatcher honors.
