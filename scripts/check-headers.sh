#!/bin/sh
# SPDX-License-Identifier: AGPL-3.0-only
# Copyright 2026 James Conway and the Netweir contributors
#
# Fails if a tracked source file doesn't start with Netweir's licence and
# copyright header (after the #! line, for a script that has one). With
# --fix, it adds the header to the files without it.
#
# Two files are left out: the scripts Netweir puts into browsers, where
# every byte is what the page or Firefox sees. helpers.js runs in each page,
# and autoconfig.js becomes Firefox's mozilla.cfg, whose first line Firefox
# skips as a comment of its own.
set -eu
cd "$(dirname "$0")/.."
fix=false
[ "${1:-}" = --fix ] && fix=true
spdx='SPDX-License-Identifier: AGPL-3.0-only'
copyright='Copyright 2026 James Conway and the Netweir contributors'
status=0
for file in $(git ls-files '*.rs' '*.py' '*.pyi' '*.go' '*.js' '*.sh' |
  grep -v -e '^crates/netweir-browser/src/helpers\.js$' \
    -e '^crates/netweir-browser/src/firefox/autoconfig\.js$'); do
  case "$file" in
    *.py | *.pyi | *.sh) c='#' ;;
    *) c='//' ;;
  esac
  want="$c $spdx
$c $copyright"
  skip=0
  if head -n 1 "$file" | grep -q '^#!'; then skip=1; fi
  have=$(tail -n +"$((skip + 1))" "$file" | head -n 2)
  [ "$have" = "$want" ] && continue
  if $fix; then
    tmp=$(mktemp)
    {
      [ "$skip" = 1 ] && head -n 1 "$file"
      printf '%s\n' "$want"
      tail -n +"$((skip + 1))" "$file"
    } > "$tmp"
    cat "$tmp" > "$file"
    rm -f "$tmp"
  else
    echo "$file: doesn't start with the SPDX and copyright header" >&2
    status=1
  fi
done
exit $status
