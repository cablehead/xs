# xs docs, served by http-nu from the Markdown in content/.
#
#   http-nu --datastar :3045 www/serve.nu
#
# Each folder under content/ is a sidebar section; each file a page, ordered
# by its frontmatter's sidebar.order.

use http-nu/datastar *
use markdown.nu *

const DIR = path self | path dirname
const CONTENT = $DIR | path join src content docs
const BASE = "/docs"

const SECTIONS = [
  [dir label];
  [getting-started "Getting Started"]
  [tutorials Tutorials]
  [how-to "How-to Guides"]
  [explanation Explanation]
  [reference Reference]
]

# Split a page into its frontmatter and its Markdown body.
def read-page [file: path] {
  let parts = open --raw $file | parse --regex '(?s)^---\n(?<meta>.*?)\n---\n(?<body>.*)' | first
  {meta: ($parts.meta | from yaml) body: $parts.body}
}

# Every page, in sidebar order: {section, slug, title, order, file}.
def pages [] {
  $SECTIONS | each {|s|
    let dir = $CONTENT | path join $s.dir
    if not ($dir | path exists) { return [] }
    ls $dir | where name =~ '\.mdx?$' | each {|f|
      let meta = (read-page $f.name).meta
      {
        section: $s.label
        slug: $"($s.dir)/($f.name | path parse | get stem)"
        title: $meta.title
        order: ($meta.sidebar?.order? | default 999)
        file: $f.name
      }
    } | sort-by order
  } | flatten
}

def sidebar [current: string] {
  pages | group-by --to-table section | each {|g|
    let items = $g.items | each {|p|
      let here = if $p.slug == $current { ' aria-current="page"' } else { "" }
      $'<li><a href="($BASE)/($p.slug)/"($here)>($p.title | escape-html)</a></li>'
    } | str join
    $"<h2>($g.section)</h2><ul>($items)</ul>"
  } | str join
}

def escape-html []: string -> string {
  str replace -a '&' '&amp;' | str replace -a '<' '&lt;' | str replace -a '>' '&gt;'
}

# The bar across the top of every page: the name, search, links out.
def topbar [] {
  # Datastar expressions hold single quotes, which this string can't
  let empty = "''"
  let get = "@get('" + $BASE + "/search')"
  $'<header data-signals:q="($empty)"><div>
<span class="crumb"><a class="wordmark" href="/">cross.<span>stream</span></a> / <a href="($BASE)/">docs</a></span>
<search>
<input type="search" placeholder="Search" aria-label="Search the docs" data-bind:q data-on:input__debounce.200ms="($get)">
<div id="results"></div>
</search>
<nav>
<button type="button" id="term-open">Terminal</button>
<a href="https://github.com/cablehead/xs">GitHub</a>
<a href="https://discord.com/invite/YNbScHBHrh">Discord</a>
</nav>
</div></header>'
}

# The terminal's panel, hidden until the top bar's Terminal button opens
# it: Linux, xs and Nushell in the browser (www/term/term.js).
def terminal [] {
  '<section id="term" hidden aria-label="terminal">
<p><span class="term-status">Starting...</span> <button type="button" class="term-close">Close</button></p>
<div class="term-screen"></div>
</section>
<script type="module" src="/term/term.js"></script>'
}

# The page's <head>, with the tags a link preview reads: the page's own
# title and description, and one picture for every docs page.
def head [title: string description: string path: string] {
  let desc = if $description == "" { "" } else {
    $'<meta name="description" content="($description | escape-html)">
<meta property="og:description" content="($description | escape-html)">
'
  }
  $'<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>($title | escape-html)</title>
<meta property="og:title" content="($title | escape-html)">
($desc)<meta property="og:image" content="https://www.cross.stream(.static-href ($DIR | path join ..) /assets/og-docs.png)">
<meta property="og:image:width" content="2600">
<meta property="og:image:height" content="1366">
<meta property="og:image:alt" content="The xs docs home, with a note pointing at the Terminal button">
<meta property="og:url" content="https://www.cross.stream($BASE)/($path)">
<meta name="twitter:card" content="summary_large_image">
<link rel="stylesheet" href="(.static-href ($DIR | path join ..) /stellar.css)">
<link rel="stylesheet" href="(.static-href ($DIR | path join ..) /base.css)">
<link rel="stylesheet" href="($BASE)/syntax.css">
<link rel="stylesheet" href="(.static-href ($DIR | path join ..) /docs/docs.css)">
<script type="module" src="($DATASTAR_JS_PATH)"></script>
</head>'
}

# The page's own contents, from its h2 and h3 headings, for the right of a
# wide window; nothing for a page with fewer than two.
def toc [body: string] {
  let hs = $body | parse --regex '<h(?<l>[23]) id="(?<id>[^"]+)">(?<h>.*?)</h[23]>'
  if ($hs | length) < 2 { return "" }
  let items = $hs | each {|h| $'<li class="l($h.l)"><a href="#($h.id)">($h.h | str replace -ra '</?a\b[^>]*>' '')</a></li>' } | str join
  $'<nav id="toc" aria-label="on this page"><h2>on this page</h2><ul>($items)</ul></nav>'
}

def layout [title: string current: string body: string description: string = ""] {
  let path = if $current == "" { "" } else { $"($current)/" }
  $'(head $"($title) - xs docs" $description $path)
<body>
<div class="page" tabindex="-1">
(topbar)
<nav id="pages">(sidebar $current)</nav>
<main><h1>($title | escape-html)</h1>($body)</main>
(toc $body)
</div>
(terminal)
</body>
</html>'
}

# The home page: the contents. Someone opening the docs wants either to start
# or to find one thing, so it says where to start, then lists every page by
# section with its one-line description. The pitch is the splash page's job.
const BLURBS = {
  "Getting Started": "Start here: install xs, then append and read your first frames."
  "Tutorials": "Build something with xs, a step at a time."
  "How-to Guides": "Recipes for a particular job."
  "Explanation": "Why xs works the way it does."
  "Reference": "Every command, option and built-in."
}

def home [] {
  let all = pages
  let sections = $SECTIONS | each {|s|
    let ps = $all | where section == $s.label
    if ($ps | is-empty) { return "" }
    let items = $ps | each {|p|
      let d = (read-page $p.file).meta.description? | default ""
      $'<li><a href="($BASE)/($p.slug)/">($p.title | escape-html)</a> <span>($d | escape-html)</span></li>'
    } | str join
    $'<section><h2>($s.label)</h2><p>($BLURBS | get $s.label)</p><ul>($items)</ul></section>'
  } | str join
  $'(head "xs docs" "The xs documentation, from installation to the command reference." "")
<body class="home">
<div class="page" tabindex="-1">
(topbar)
<main>
<h1>xs docs</h1>
<aside class="term-note"><svg viewBox="0 0 24 40" preserveAspectRatio="none" aria-hidden="true"><path d="M12 40 C4 30, 20 22, 12 10"/><path class="head" d="M3 13 L12 -2 L21 13 z"/></svg><p>The Terminal button runs xs and Nushell in your browser with a store already started, so you can follow <a href="($BASE)/getting-started/first-stream/">Your First Stream</a> without installing anything.</p></aside>
<p class="lede"><code>xs</code> is an event stream store for personal, local-first use. New to it? Read <a href="($BASE)/getting-started/installation/">Installation</a>, then <a href="($BASE)/getting-started/first-stream/">Your First Stream</a>.</p>
<div class="contents">($sections)</div>
</main>
</div>
(terminal)
</body>
</html>'
}

# Search: every page whose title or text holds the words, the title matches
# first, each with the line it was found on. Read from the Markdown on each
# request, as the pages are.
def search [q: string] {
  let words = $q | str lowercase | split words | where ($it | str length) > 1
  if ($words | is-empty) { return '<div id="results"></div>' }
  let hits = pages | each {|p|
    let title = $p.title | str lowercase
    let doc = read-page $p.file
    let lines = $doc.body | lines | where {|l| ($l | str trim) != "" and not ($l | str starts-with "```") }
    let found = $lines | where {|l| let low = $l | str lowercase; $words | all {|w| $low | str contains $w } }
    let in_title = $words | all {|w| $title | str contains $w }
    if (not $in_title) and ($found | is-empty) { return null }
    # the line it was found on, or the page's description when only the title matched
    {page: $p score: ((if $in_title { 100 } else { 0 }) + ($found | length)) line: ($found | get 0? | default ($doc.meta.description? | default ""))}
  } | compact | sort-by score --reverse | first 8
  if ($hits | is-empty) { return $'<div id="results"><p>Nothing matches ($q | escape-html).</p></div>' }
  let items = $hits | each {|h|
    # the line as text: a link keeps its words, Markdown marks go
    let snippet = $h.line | str replace -ra '\[([^\]]*)\]\([^)]*\)' '$1' | str replace -ra '^[#>|\s-]+|[`*]' '' | str trim | str substring 0..140 | escape-html
    $'<li><a href="($BASE)/($h.page.slug)/"><span>($h.page.title | escape-html)</span> <small>($h.page.section)</small><p>($snippet)</p></a></li>'
  } | str join
  $'<div id="results"><ul>($items)</ul></div>'
}

# The demo page: for each example, its Markdown, the code that lays it out,
# and the result.
def demo [] {
  let src = open --raw ($DIR | path join markdown.nu)
  let code = {|name| $src | parse --regex ('(?s)# demo:' + $name + '\n(?<c>.*?)# /demo:' + $name) | get 0.c | str trim }
  [[name title]; [tabs Tabs] [session "Command and output"]] | each {|d|
    let md = open --raw ($DIR | path join demo $"($d.name).md")
    $'<h2>($d.title)</h2>
<h3>The Markdown, demo/($d.name).md</h3>
<pre class="source">($md | escape-html)</pre>
<h3>The code, in markdown.nu</h3>
<pre class="source">(do $code $d.name | escape-html)</pre>
<h3>Rendered</h3>
<div class="rendered">(md render $md)</div>'
  } | str join "\n"
}

{|req|
  let path = $req.path | str replace -r $'^($BASE)' ''
  let slug = $path | str trim --char '/'
  let page = pages | where slug == $slug | get 0?
  if $page != null {
    let p = read-page $page.file
    layout $page.title $page.slug (md render (open --raw $page.file)) ($p.meta.description? | default "")
  } else if $slug == "search" {
    # a GET carries its signals in the query, so there is no body to read
    let q = "" | from datastar-signals $req | get q? | default ""
    search $q | to datastar-patch-elements | to sse
  } else if $slug == "syntax.css" {
    # code colours: Dracula in dark mode, as the Astro docs used; GitHub's
    # in light mode, against Sunlit brick
    $"@media \(prefers-color-scheme: dark\) {(.highlight theme Dracula)}\n@media \(prefers-color-scheme: light\) {(.highlight theme GitHub)}" | metadata set { merge {'http.response': {headers: {content-type: "text/css"}}} }
  } else if ($path | str starts-with "/assets/") {
    # the pages link images as ../../../assets/..., which from /docs/<section>/<page>/ lands here
    .static ($DIR | path join src) $path
  } else if $slug == "demo" {
    layout "Layout in Markdown" "demo" (demo)
  } else if $slug == "" {
    home
  } else {
    .static $DIR $path
  }
}
