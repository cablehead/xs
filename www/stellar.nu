# www/stellar.nu: the site's stellar.css, cut to the values its pages use,
# and the check that every value a page uses is defined, and every value
# defined is used.
#
#   nu www/stellar.nu build   # run Stellar on stellar.config.json, keep what's used
#   nu www/stellar.nu check   # fail on any --name used but defined nowhere,
#                             # or defined but used nowhere
#
# Stellar writes every step of every ramp in stellar.config.json. The pages
# use a few of them, so build keeps the custom properties the site refers to
# (in its CSS, its HTML and the Nushell that draws it), and any that those
# refer to in turn. check runs in CI: a name used but defined nowhere is an
# error, as an undefined name is to a compiler, and so is a name defined
# that nothing uses, as an unused variable is to a linter.

const SITE = path self | path dirname

# What the site is made of, stellar.css aside: its CSS, its HTML, and the
# Nushell that writes pages and scripts.
def sources [] {
  glob ($SITE | path join "**" "*.{css,html,nu}")
  | where {|f| ($f | path basename) not-in [stellar.css stellar.nu] and not ($f | str contains "/src/content/") and not ($f | str contains "/term/files/") }
}

# Names a text refers to: var(--name), or "--name" in quotes, as a script
# reads one with getPropertyValue("--name"). A Nushell flag (--raw) is
# neither. A name ending in - is a prefix a page completes as it draws, as
# in var(--brand-{{ kind }}).
def refs [text: string] {
  $text | parse --regex '(?:var\(\s*|["\x27])(?<n>--[a-z][a-z0-9-]*)' | get n | uniq
}

# Names a text defines: --name followed by a colon.
def defs [text: string] {
  $text | parse --regex '(?<n>--[a-z][a-z0-9-]*)\s*:' | get n | uniq
}

# The custom properties the site's own files use.
def used [] {
  sources | each {|f| refs (open --raw $f) } | flatten | uniq
}

# Each --name: value a text defines, with the names its value refers to.
def decls [text: string] {
  $text | parse --regex '(?<n>--[a-z][a-z0-9-]*)\s*:(?<v>[^;{}]*)' | each {|d| {name: $d.n refs: (refs $d.v)} }
}

# The names a page or rule uses for itself, not to define another name: a
# CSS file's references outside its --name: value declarations, and every
# reference in HTML and Nushell.
def roots [] {
  sources | each {|f|
    let t = open --raw $f
    if ($f | str ends-with ".css") { refs ($t | str replace --all --regex '--[a-z][a-z0-9-]*\s*:[^;{}]*' '') } else { refs $t }
  } | flatten | uniq
}

# A name is live when a root uses it, or a live name's value refers to it.
# A name ending in - is a prefix: every name it starts is live.
def live [defs: list] {
  let match = {|seen, name| $seen | any {|n| $n == $name or (($n | str ends-with '-') and ($name | str starts-with $n)) } }
  mut seen = roots
  loop {
    let s = $seen
    let more = $defs | where {|d| do $match $s $d.name } | get refs | flatten | uniq | where {|n| $n not-in $s }
    if ($more | is-empty) { break }
    $seen = $seen | append $more
  }
  $seen
}

export def main [] { help main }

# Run Stellar, then write stellar.css with only the values the site uses.
export def "main build" [] {
  let tmp = mktemp -d
  cp ($SITE | path join stellar.config.json) $tmp
  do { cd $tmp; ^stellar gen -f } | ignore
  let full = open --raw ($tmp | path join css stellar.css)
  rm -r $tmp
  let import = $full | parse --regex '(?<i>@import[^;]+;)' | get i | str join
  # each top-level :root or :root.dark block, its declarations in order
  let blocks = $full | parse --regex '(?<sel>:root(?:\.dark)?)\{(?<body>[^{}]*)\}'
  | each {|b| {sel: $b.sel decls: ($b.body | split row ';' | where {|d| ($d | str trim) != '' } | each {|d| {name: ($d | split row ':' | first | str trim) decl: $d} })} }
  let defined = $blocks | get decls | flatten | get name | uniq
  # keep what the site uses, then what those values use, until nothing new
  let u = used
  mut keep = $defined | where {|d| $d in $u or ($u | any {|n| ($n | str ends-with '-') and ($d | str starts-with $n) }) }
  loop {
    let k = $keep
    let more = $blocks | get decls | flatten | where {|d| $d.name in $k } | each {|d| refs $d.decl } | flatten | where {|n| $n in $defined and $n not-in $k } | uniq
    if ($more | is-empty) { break }
    $keep = $keep | append $more
  }
  let k = $keep
  let css = $blocks
  | each {|b| {sel: $b.sel decls: ($b.decls | where {|d| $d.name in $k } | get decl)} }
  | where {|b| $b.decls | is-not-empty }
  | each {|b| $"($b.sel){($b.decls | str join ';')}" }
  | str join "\n"
  let head = "/* stellar.css: written by `nu www/stellar.nu build` from stellar.config.json,\n   with only the values the site uses. Don't edit; change the config and build. */"
  [$head $import $css] | str join "\n" | save -f ($SITE | path join stellar.css)
  print $"stellar.css: ($k | length) of ($defined | length) values kept"
}

# Fail on any custom property the site uses that nothing defines.
export def "main check" [] {
  # defined in CSS, stellar.css included, or inline in a page (style="--kind: ...")
  let defined = sources | append ($SITE | path join stellar.css) | each {|f| defs (open --raw $f) } | flatten | uniq
  let missing = used | where {|n| if ($n | str ends-with '-') { not ($defined | any {|d| $d | str starts-with $n }) } else { $n not-in $defined } }
  # defined in the site's CSS or stellar.css, but neither a page nor a live
  # value uses it: dead weight, or a name a page lost
  let defs = sources | append ($SITE | path join stellar.css) | where {|f| $f | str ends-with ".css" } | each {|f| decls (open --raw $f) } | flatten
  let l = live $defs
  let unused = $defs | get name | uniq | where {|d| not ($l | any {|n| $n == $d or (($n | str ends-with '-') and ($d | str starts-with $n)) }) }
  if ($missing | is-not-empty) { print $"used but defined nowhere: ($missing | str join ', ')" }
  if ($unused | is-not-empty) { print $"defined but used nowhere: ($unused | str join ', ')" }
  if ($missing | is-not-empty) or ($unused | is-not-empty) { exit 1 }
  print $"(used | length) custom properties used, all defined; ($defs | get name | uniq | length) defined, all used"
}
