{
  run: {|frame, state|
    if $frame.topic != "pb.recv" { return {next: $state} }

    let data = .cas $frame.hash | from json | get types

    $data | get -o "public.png" | if ($in | is-not-empty) {
      $in | decode base64 | .append content --meta {
        updates: $frame.id
        content_type: "image"
      }
      return {next: $state}
    }

    $data | get -o "public.utf8-plain-text" | if ($in | is-not-empty) {
      $in | decode base64 | decode | .append content --meta {updates: $frame.id}
      return {next: $state}
    }

    {out: $frame, next: $state}
  }
}
