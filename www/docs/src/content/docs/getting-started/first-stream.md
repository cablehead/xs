---
title: Your First Stream
description: Create and interact with your first event stream
sidebar:
  order: 2
---

Let's create your first event stream.

> [!TIP]
> **The browser terminal**
>
> The [Terminal](#term-open) button at the top of the page opens Linux, xs and
> Nushell in your browser. It has already started a store in the default place
> and loaded `xs.nu`, so skip the prerequisites, the Serve section and
> `XS_ADDR`, and start at [Client](#client).

> [!TIP]
> **Prerequisites**
>
> Before starting, make sure you have:
> 1. Run `xs nu --install` once to install the Nushell integration
> 2. Started a new Nushell session (or run `use xs.nu *`)
> 3. Have **two terminal windows** ready: one for the server, one for the client
>
> See the [installation guide](../installation/) for details.

## Serve

Unlike `sqlite`, which operates directly on the file system, `xs` requires a
running process to manage access to the local store. This enables features like
subscribing to real-time updates from the event stream.

Start an `xs` store in a dedicated window:

```bash
xs serve ./store
```

```text output
13:35:16.868 TRACE         event src/main.rs:185 Starting server with path: "./store"                                                                    xs:185
13:35:16.957  INFO         read options=ReadOptions { follow: On, tail: false, last_id: None, limit: None }                                      xs::store:174
13:35:16.957  INFO         read options=ReadOptions { follow: On, tail: true, last_id: None, limit: None }                                       xs::store:174
13:35:16.963  INFO     5ms insert_frame frame=Frame { id: "03d4por2p16i05i81fjy0fx8u", topic: "xs.start", hash: None, meta: None, ttl: None }    xs::store:410
13:35:16.963 0fx8u xs.start
13:35:16.968  INFO         read options=ReadOptions { follow: On, tail: false, last_id: None, limit: None }                                      xs::store:174
```

For a long-running setup you might run `xs serve ~/.local/share/cross.stream/store`
under a process supervisor. This is the default location used by
`xs.nu` when `$env.XS_ADDR` isn't set. Here we keep the demo scoped to `./store`.

To point tools at another store, set `XS_ADDR`. This can be done temporarily with `with-env`:

```bash
with-env {XS_ADDR: "./store"} { .cat }
```

> [!CAUTION]
> **Set XS_ADDR for this tutorial**
>
> Since we're using `./store` instead of the default location, set `XS_ADDR`
> in your client terminal before running any commands:
>
> ```nushell
> $env.XS_ADDR = "./store" | path expand
> ```
>
> Without this, the client will try to connect to the default path
> (`~/.local/share/cross.stream/store`) and fail with a connection error
> (on Windows, this may appear as "dead network (os error 10050)").

## Client

### `append` command

OK! Let's append our first event:

<!-- tabs -->

#### nushell

```nushell
.append notes --meta {text: "a quick note"}
```

```text output
───────┬─────────────────────────────
 topic │ notes
 id    │ 03d4q1qhbiv09ovtuhokw5yxv
 hash  │
 meta  │ {text: "a quick note"}
 ttl   │ forever
───────┴─────────────────────────────
```

#### bash

```bash
xs append ./store notes --meta '{"text":"a quick note"}'
```

```json output
{"topic":"notes","id":"03d4qic9vqkve1krajjtlbavd","hash":null,"meta":{"text":"a quick note"},"ttl":"forever"}
```

<!-- /tabs -->

### `cat` command

and then `cat` the stream:

<!-- tabs -->

#### nushell

```nushell
.cat
```

```text output
─#─┬──topic───┬────────────id─────────────┬─hash─┬──────────meta──────────
 0 │ xs.start │ 03d4q1o70y6ek0ig8hwy9q00n │      │
 1 │ notes    │ 03d4q1qhbiv09ovtuhokw5yxv │      │ {text: "a quick note"}
───┴──────────┴───────────────────────────┴──────┴────────────────────────
```

These are the raw `frames` on the stream. Structured data lives inline in the
`meta` field. We have the full expressiveness of Nushell available to us --
for example, we can read the note text directly:

```nushell
.cat | last | $in.meta.text
```

```text output
a quick note
```

#### bash

```bash
xs cat ./store
```

```json output
{"topic":"xs.start","id":"03d4qiab9g5vagrlrvxa2vjw0","hash":null,"meta":null,"ttl":null}
{"topic":"notes","id":"03d4qic9vqkve1krajjtlbavd","hash":null,"meta":{"text":"a quick note"},"ttl":"forever"}
```

These are the raw `frames` on the stream. Structured data lives inline in the
`meta` field:

```bash
xs cat ./store | tail -n1 | jq -r .meta.text
```

```text output
a quick note
```

<!-- /tabs -->

> [!TIP]
> **When to use CAS**
>
> For binary content or large blobs, `xs` provides Content-Addressable Storage
> (CAS). Pipe content directly to `.append` and it gets stored in CAS,
> referenced by a content hash. For structured data, prefer `--meta`. Read more
> about the [architecture](../../explanation/architecture/).

### `.last` command

Let's submit another note:

<!-- tabs -->

#### nushell

```nushell
.append notes --meta {text: "submit TPS report"}
```

The stream now holds both notes:

```nushell
.cat
```

```text output
─#─┬──topic───┬────────────id─────────────┬─hash─┬──────────────meta──────────────
 0 │ xs.start │ 03d4q1o70y6ek0ig8hwy9q00n │      │
 1 │ notes    │ 03d4q1qhbiv09ovtuhokw5yxv │      │ {text: "a quick note"}
 2 │ notes    │ 03d4qbrxizqgav09m7hicksb0 │      │ {text: "submit TPS report"}
───┴──────────┴───────────────────────────┴──────┴────────────────────────────────
```

We can get the most recent note on the stream using the `.last` command:

```nushell
.last notes
```

```text output
───────┬─────────────────────────────────
 topic │ notes
 id    │ 03d4qbrxizqgav09m7hicksb0
 hash  │
 meta  │ {text: "submit TPS report"}
 ttl   │ forever
───────┴─────────────────────────────────
```

```nushell
.last notes | $in.meta.text
```

```text output
submit TPS report
```

#### bash

```bash
xs append ./store notes --meta '{"text":"submit TPS report"}'
```

The stream now holds both notes:

```bash
xs cat ./store
```

```json output
{"topic":"xs.start","id":"03d4qiab9g5vagrlrvxa2vjw0","hash":null,"meta":null,"ttl":null}
{"topic":"notes","id":"03d4qic9vqkve1krajjtlbavd","hash":null,"meta":{"text":"a quick note"},"ttl":"forever"}
{"topic":"notes","id":"03d4qjwnhwudlfyg1ygemmt7b","hash":null,"meta":{"text":"submit TPS report"},"ttl":"forever"}
```

We can get the most recent note on the stream using the `last` command:

```bash
xs last ./store notes
```

```json output
{"topic":"notes","id":"03d4qjwnhwudlfyg1ygemmt7b","hash":null,"meta":{"text":"submit TPS report"},"ttl":"forever"}
```

```bash
xs last ./store notes | jq -r .meta.text
```

```text output
submit TPS report
```

<!-- /tabs -->

### riffing

Finally, let's pull a list of all our notes.

<!-- tabs -->

#### nushell

`--topic` filters the stream by topic:

```nushell
.cat --topic notes | get meta.text
```

```text output
───┬───────────────────
 0 │ a quick note
 1 │ submit TPS report
───┴───────────────────
```

Each frame's id carries the time it was written, and `--with-timestamp` adds
it as a column. Nushell reads it as a date, so we can see when we wrote each
note:

```nushell
.cat --topic notes --with-timestamp | select timestamp meta.text
```

```text output
─#─┬───timestamp───┬─────meta.text─────
 0 │ 4 minutes ago │ a quick note
 1 │ 1 minute ago  │ submit TPS report
───┴───────────────┴───────────────────
```

how long we took between them:

```nushell
.cat --topic notes --with-timestamp | get timestamp | $in.1 - $in.0
```

```text
3min 12sec
```

and which notes are from the last hour:

```nushell
.cat --topic notes --with-timestamp | where timestamp > ((date now) - 1hr) | get meta.text
```

Fun!

#### bash

`--topic` filters the stream by topic:

```bash
xs cat ./store --topic notes | jq -r .meta.text
```

```text output
a quick note
submit TPS report
```

Each frame's id carries the time it was written, and `--with-timestamp` adds
it to each frame, so we can see when we wrote each note:

```bash
xs cat ./store --topic notes --with-timestamp | jq -r '[.timestamp, .meta.text] | @tsv'
```

```text
2026-12-01T02:30:07.316+00:00	a quick note
2026-12-01T02:30:09.343+00:00	submit TPS report
```

<!-- /tabs -->
