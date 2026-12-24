# SPDX-License-Identifier: AGPL-3.0-only
# Copyright 2026 James Conway and the Netweir contributors
"""Writes a profile's recordings from what record.py wrote.

    python3 scripts/record/trim.py DIR NAME REFERENCE

DIR holds record.py's output, one SCENARIO.json each. NAME is the new
profile (chrome-160-macos), REFERENCE one already in profiles/ for the
same browser (chrome-159-macos). For each scenario REFERENCE has, this
writes profiles/NAME<suffix>.capture.json. The navigation, post and image
scenarios keep, in order, the requests REFERENCE's file has, matched by
path: a browser's extra requests (a favicon, a preconnect) go. The HTTP/3
and login ones are kept whole, as their tests read them whole.
"""

import json
import os
import sys

SUFFIX = {
    "nav": "",
    "nav1": ".http1",
    "post": ".post",
    "post1": ".post.http1",
    "image": ".image",
    "image1": ".image.http1",
    "auth": ".auth",
    "auth1": ".auth.http1",
    "authh3": ".auth.h3",
    "h3": ".h3",
    "zrtt": ".h3-0rtt",
    "zrttq": ".h3-0rtt-qpack",
    "qpack": ".h3-qpack",
    "qpacku": ".h3-qpack-unblocked",
    "qpack1m": ".h3-qpack-1mib",
}
TRIMMED = ("nav", "nav1", "post", "post1", "image", "image1")

source, name, reference = sys.argv[1:4]
profiles = os.path.join(
    os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))), "profiles"
)
failed = False
for scenario, suffix in SUFFIX.items():
    ref = os.path.join(profiles, f"{reference}{suffix}.capture.json")
    if not os.path.exists(ref):
        continue
    src = os.path.join(source, f"{scenario}.json")
    if not os.path.exists(src):
        print(f"{scenario}: not recorded")
        failed = True
        continue
    with open(src) as f:
        raw = json.load(f)
    with open(ref) as f:
        want = [c["path"] for c in json.load(f)]
    kept = raw
    if scenario in TRIMMED:
        kept, i = [], 0
        for capture in raw:
            if i < len(want) and capture["path"] == want[i]:
                kept.append(capture)
                i += 1
        if i != len(want):
            print(f"{scenario}: {reference} has {want}, the recording {[c['path'] for c in raw]}")
            failed = True
            continue
    with open(os.path.join(profiles, f"{name}{suffix}.capture.json"), "w") as f:
        json.dump(kept, f, indent=2)
        f.write("\n")
    print(f"{scenario}: {len(raw)} requests, {len(kept)} kept")
sys.exit(1 if failed else 0)
