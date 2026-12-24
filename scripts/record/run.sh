#!/bin/sh
# SPDX-License-Identifier: AGPL-3.0-only
# Copyright 2026 James Conway and the Netweir contributors
# Records scenarios on Linux in a container, each under Xvfb with a
# 1920x1080 screen, into DIR/BROWSER/SCENARIO.json:
#
#   CHROME_VERSION=159.0.8154.112 FIREFOX_VERSION=162.0.1 \
#     sh scripts/record/run.sh DIR BROWSER SCENARIO[:RUNS]...
#
# then: python3 scripts/record/trim.py DIR/BROWSER chrome-159-linux chrome-159-macos
#
# The capture server is built in the container, into a volume of its own,
# so it doesn't mix with the host's target/.
set -eu
dir=$1 browser=$2
shift 2
root=$(cd "$(dirname "$0")/../.." && pwd)
docker build -q -t netweir-record \
  --build-arg CHROME_VERSION="$CHROME_VERSION" --build-arg FIREFOX_VERSION="$FIREFOX_VERSION" \
  "$root/scripts/record" > /dev/null
mkdir -p "$dir/$browser"
docker run --rm -v "$root:/src" -v "$(cd "$dir" && pwd):/out" \
  -v netweir-record-target:/target -v netweir-record-cargo:/root/.cargo/registry \
  -e CARGO_TARGET_DIR=/target -e NETWEIR_CAPTURE=/target/debug/capture -e LANG=en_US.UTF-8 \
  netweir-record sh -c '
    set -e
    cd /src && cargo build -q -p netweir-fingerprint --bin capture
    b=$1; shift
    for a in "$@"; do
      s=${a%%:*} n=1
      [ "$s" != "$a" ] && n=${a#*:}
      xvfb-run -a -s "-screen 0 1920x1080x24" \
        python3 /src/scripts/record/record.py "$b" "$s" "/out/$b/$s.json" "$n" 2>> "/out/$b/err.log" | tail -1
    done' sh "$browser" "$@"
