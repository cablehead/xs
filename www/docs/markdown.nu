# --- render: Markdown as data, laid out by this code ---------------------
#
# A page is read with `from md --verbose`: a list of nodes, each with its
# type, its lines in the file, and (for code) its language and extra words.
# Most nodes render as they are. Two kinds of group draw differently:
#   - tabs: whatever sits between `<!-- tabs -->` and `<!-- /tabs -->`.
#     The first heading inside sets the level, and each heading at that
#     level becomes a tab, labelled with its text. Groups with the same
#     labels switch together. GitHub hides the comments.
#   - command and output: a code block followed by one marked `output`
#     (```json output) is drawn as one figure.
# One HTML tag passes through as written: `<mux-player>`, Mux's video
# player. Every other tag is escaped by `.md`. The player's script goes in
# once, just before the first player on the page.
# A ```mermaid block becomes a diagram, drawn in the browser by mermaid's
# script, which also goes in once, before the first diagram.

def node-text []: record -> string {
  let n = $in
  ($n.attrs?.value? | default "") + ($n.children? | default [] | each { node-text } | str join)
}

# The Markdown of nodes, from the first one's first line to the last one's last.
def md-of [lines: list<string> nodes: list] {
  if ($nodes | is-empty) { return "" }
  $lines | slice (($nodes | first).position.start.line - 1)..(($nodes | last).position.end.line - 1)
  | str join "\n" | .md | get __html
}

# demo:tabs
def tabs-html [lines: list<string> nodes: list] {
  # the first heading inside sets the level of the tab headings
  let tab_head = $nodes | where type =~ '^h[1-6]$' | get 0?.type? | default "h3"
  # what comes before the first tab heading draws as usual, above the tabs
  let lead = $nodes | take while {|n| $n.type != $tab_head }
  let tabs = $nodes | skip ($lead | length) | reduce --fold [] {|n acc|
    if $n.type == $tab_head {
      $acc | append {label: ($n | node-text) nodes: []}
    } else if ($acc | is-empty) {
      $acc
    } else {
      $acc | update (($acc | length) - 1) {|t| $t | update nodes ($t.nodes | append $n) }
    }
  }
  # groups with the same labels share one signal, so they switch together.
  # A group's panes share one place and the others are hidden, not removed,
  # so a group keeps the height of its tallest pane and a switch moves
  # nothing on the page.
  let signal = "tab_" + ($tabs | get label | sort | str join "_" | str replace -ra '[^a-zA-Z0-9_]' '_')
  let first = $tabs | first | get label
  let buttons = $tabs | each {|t|
    # groups with the same tabs switch together, so ones above can change
    # height: once the panes have switched, the clicked tab is put back
    # where it was on screen, with the browser's scroll anchoring off for
    # that moment (it moved the tab by up to 91px)
    $"<button role=\"tab\" data-on:click=\"let y = el.getBoundingClientRect\(\).top, d = document.documentElement.style; d.overflowAnchor = 'none'; $($signal) = '($t.label)'; requestAnimationFrame\(\(\) => { \(getComputedStyle\(el.closest\('.page'\)\).overflowY == 'auto' ? el.closest\('.page'\) : window\).scrollBy\({top: el.getBoundingClientRect\(\).top - y, behavior: 'instant'}\); d.overflowAnchor = '' }\)\" data-attr:aria-selected=\"$($signal) == '($t.label)'\">($t.label)</button>"
  } | str join
  let panels = $tabs | each {|t|
    $"<section role=\"tabpanel\"(if $t.label != $first { ' aria-hidden=\"true\"' } else { '' }) data-attr:aria-hidden=\"$($signal) != '($t.label)'\">(render-nodes $lines $t.nodes)</section>"
  } | str join
  (render-nodes $lines $lead) + $"<div class=\"tabs\" data-signals:($signal)=\"'($first)'\"><div role=\"tablist\">($buttons)</div>($panels)</div>"
}
# /demo:tabs

# demo:session
def session-html [lines: list<string> command: record output: record] {
  # copy takes the command alone: output has no button
  $'<figure class="session">(code-html $lines $command)(md-of $lines [$output])</figure>'
}
# /demo:session

# A code block with a copy button at its top right, as n2's and http-nu's
# pages have: it copies the code, and shows a check for a moment.
const COPY_ICON = '<svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true"><rect x="9" y="9" width="13" height="13" rx="2"/><path d="M5 15H4a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2v1"/></svg><svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true"><polyline points="20 6 9 17 4 12"/></svg>'
def code-html [lines: list<string> node: record]: nothing -> string {
  let copy = $"<button type=\"button\" class=\"copy\" aria-label=\"copy\" onclick=\"navigator.clipboard.writeText\(this.nextElementSibling.innerText\); this.dataset.copied = ''; setTimeout\(\(\) => delete this.dataset.copied, 1500\)\">($COPY_ICON)</button>"
  md-of $lines [$node] | str replace -r '(<pre[^>]*>)' $"${1}($copy)"
}

# The source lines of nodes, as written.
def raw-of [lines: list<string> nodes: list] {
  $lines | slice (($nodes | first).position.start.line - 1)..(($nodes | last).position.end.line - 1) | str join "\n"
}

def is-player [lines: list<string>]: record -> bool {
  $in.type == "html" and (raw-of $lines [$in] | str trim | str starts-with "<mux-player")
}

const MERMAID_SCRIPT = '<script type="module">
import mermaid from "https://cdn.jsdelivr.net/npm/mermaid@11.17.2/dist/mermaid.esm.min.mjs"
// mermaid draws on load by itself, with its own colours, unless told not to
mermaid.initialize({ startOnLoad: false })
// mermaid takes hex colours, so each colour token of the page is read
// back through a canvas, which turns any CSS colour into its pixel. It
// waits for the page to load, so the stylesheets are there to read.
if (document.readyState !== "complete") await new Promise(done => addEventListener("load", done))
const page = getComputedStyle(document.body)
const ink = document.createElement("canvas").getContext("2d")
const hex = name => {
  ink.fillStyle = page.getPropertyValue(name).trim(); ink.fillRect(0, 0, 1, 1)
  return "#" + [...ink.getImageData(0, 0, 1, 1).data].slice(0, 3).map(v => v.toString(16).padStart(2, "0")).join("")
}
mermaid.initialize({ startOnLoad: false, theme: "base", fontFamily: page.fontFamily, themeVariables: {
  darkMode: true, fontFamily: page.fontFamily, background: hex("--bg"),
  primaryColor: hex("--surface"), primaryTextColor: hex("--fg"), primaryBorderColor: hex("--accent"),
  secondaryColor: hex("--surface-2"), tertiaryColor: hex("--bg"),
  lineColor: hex("--fg-quiet"), textColor: hex("--fg"),
  clusterBkg: hex("--bg"), clusterBorder: hex("--line-c"), edgeLabelBackground: hex("--bg"),
} })
await mermaid.run()
</script>'

def is-diagram []: record -> bool {
  $in.type == "code" and ($in.attrs.lang? | default "") == "mermaid"
}

const MUX_SCRIPT = '<script src="https://cdn.jsdelivr.net/npm/@mux/mux-player@3.14.1" defer></script>'

def is-comment [word: string]: record -> bool {
  $in.type == "html" and ($in.attrs.value? | default "" | str trim) =~ $'^<!--\s*($word)\s*-->$'
}

# Draw a run of nodes: command and output pairs as one figure, tab groups as
# tabs, everything else as it is.
def render-nodes [lines: list<string> nodes: list]: nothing -> string {
  mut out = []
  mut i = 0
  let count = $nodes | length
  while $i < $count {
    let n = $nodes | get $i
    let next = $nodes | get -o ($i + 1)
    if $n.type == "code" and $next != null and $next.type == "code" and ($next.attrs.meta? | default "" | split words | any {|w| $w == "output" }) {
      $out = ($out | append (session-html $lines $n $next))
      $i = $i + 2
    } else if ($n | is-diagram) {
      let src = $n.attrs.value | str replace -a '&' '&amp;' | str replace -a '<' '&lt;' | str replace -a '>' '&gt;'
      $out = ($out | append $'<pre class="mermaid">($src)</pre>')
      $i = $i + 1
    } else if ($n | is-player $lines) {
      $out = ($out | append (raw-of $lines [$n]))
      $i = $i + 1
    } else if ($n | is-comment "tabs") {
      # the group runs to its closing comment, or to the end of the page
      let rest = $nodes | skip ($i + 1)
      let len = $rest | take while {|x| not ($x | is-comment "/tabs") } | length
      $out = ($out | append (tabs-html $lines ($rest | first $len)))
      $i = $i + 2 + $len
    } else if $n.type == "code" and not ($n.attrs.meta? | default "" | split words | any {|w| $w == "output" }) {
      $out = ($out | append (code-html $lines $n))
      $i = $i + 1
    } else if $n.type =~ '^h[1-6]$' {
      # a heading takes an id from its words, so a page can link to it, as
      # [Client](#client)
      let h = md-of $lines [$n]
      let id = $h | str replace -a -r '<[^>]+>' '' | str downcase | str replace -a -r '[^a-z0-9]+' '-' | str trim -c '-'
      $out = ($out | append ($h | str replace -r '^<(h[1-6])>' $'<$1 id="($id)">'))
      $i = $i + 1
    } else {
      $out = ($out | append (md-of $lines [$n]))
      $i = $i + 1
    }
  }
  $out | str join "\n"
}

# `from md --verbose` lists a paragraph's text, links and inline code, and
# a table's or list's lines, as separate nodes. Merge nodes that share a line,
# or sit on the next line with no blank between, into one block, and the
# items of one list across blank lines. Headings, code blocks and comments
# stay apart, since tabs and command blocks are found by them.
def blocks [lines: list<string> nodes: list]: nothing -> list {
  $nodes | reduce --fold [] {|n acc|
    let last = $acc | last
    let apart = ($n.type =~ '^(h[1-6]|code|html)$') or ($last != null and ($last.type =~ '^(h[1-6]|code|html)$'))
    # a list whose items have blank lines between them is still one list
    let same_list = $last != null and $n.type == "list" and $last.type == "list" and ($lines | slice ($last.position.end.line)..($n.position.start.line - 2) | all {|l| ($l | str trim) == "" })
    if $last != null and ($n.position.start.line <= $last.position.end.line or $same_list or (not $apart and $n.position.start.line == $last.position.end.line + 1)) {
      let end = [$last.position.end.line $n.position.end.line] | math max
      $acc | update (($acc | length) - 1) {|b| $b | update position.end.line $end }
    } else {
      $acc | append $n
    }
  }
}

export def "md render" [text: string]: nothing -> string {
  let lines = $text | lines
  let html = render-nodes $lines (blocks $lines ($text | from md --verbose | where type != yaml))
  # str replace changes only the first match
  $html | str replace "<mux-player" $"($MUX_SCRIPT)\n<mux-player"
  | str replace '<pre class="mermaid">' $"($MERMAID_SCRIPT)\n<pre class=\"mermaid\">"
}
