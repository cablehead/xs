# The docs terminal's Nushell config: no banner, compact tables, and a
# short prompt with nothing on the right. Loads xs.nu's commands.

$env.config.show_banner = false

$env.config.table.mode = "compact"
$env.config.table.header_on_separator = true
$env.config.table.trim = {methodology: "truncating" truncating_suffix: "..."}
$env.config.table.abbreviated_row_count = 40
$env.config.table.show_empty = false

# the directory, each part but the last cut to its ends past 8 characters
def abrv [] {
  let s = $in
  if ($s | str length) <= 8 { return $s }
  let length = $s | str length
  ($s | str substring 0..2) + ".." + ($s | str substring ($length - 3)..$length)
}

$env.PROMPT_COMMAND_RIGHT = {|| "" }
$env.PROMPT_COMMAND = {||
  let home = $nu.home-dir
  let dir = if ($env.PWD | str starts-with $home) { $env.PWD | str replace $home "~" } else { $env.PWD }
  let parts = $dir | path split
  $parts | first (($parts | length) - 1) | each { abrv } | append ($parts | last) | path join
}
$env.PROMPT_INDICATOR = {|| " > " }
$env.PROMPT_MULTILINE_INDICATOR = {|| "   " }

use /mnt/xs/xs.nu *
