# www/term/fetch.nu: download the docs terminal's files named in pins.nuon
# into www/term/files/, checking each against its SHA-256. A file already
# fetched at its pinned hash is left alone, so this runs on every start of
# the site and only downloads after a pin changes.
#
#   nu www/term/fetch.nu
#
# Needs curl, tar and gzip beside nu.

const DIR = path self | path dirname

def main [] {
  let out = $DIR | path join files
  mkdir $out
  for p in (open ($DIR | path join pins.nuon)) {
    let mark = $out | path join $".($p.name).sha256"
    if ($mark | path exists) and ((open --raw $mark | str trim) == $p.sha256) { continue }
    print $"term: fetching ($p.name)"
    let tmp = mktemp -d
    let got = $tmp | path join download
    ^curl -fsSL -o $got $p.url
    let sum = open --raw $got | hash sha256
    if $sum != $p.sha256 {
      rm -rf $tmp
      error make {msg: $"term: ($p.name) has sha256 ($sum), pinned ($p.sha256)"}
    }
    match $p.unpack {
      "sdk" => {
        # the browser module and the files it loads beside itself; the
        # tarball's node and CLI builds stay out
        ^tar -xzf $got -C $tmp
        let dist = $tmp | path join package dist
        let dest = $out | path join unkernel
        rm -rf $dest
        mkdir $dest
        for f in [web.mjs _chunks unkernel.wasm virgl.mjs virgl.wasm kwvk-naga.wasm] { cp -r ($dist | path join $f) $dest }
      }
      "file" => { mv -f $got ($out | path join $p.file) }
      "binary" => {
        ^tar -xzf $got -C $tmp $p.member
        ^gzip -9 -c ($tmp | path join $p.member) | save -f --raw ($out | path join $p.file)
      }
    }
    rm -rf $tmp
    $p.sha256 | save -f $mark
  }
  # the Nushell module for xs, from this checkout, so it matches the docs
  cp -f ($DIR | path join .. .. xs.nu) ($out | path join xs.nu)
}
