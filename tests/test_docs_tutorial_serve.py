# SPDX-License-Identifier: AGPL-3.0-only
# Copyright 2026 James Conway and the Netweir contributors
"""docs/tutorial-serve.md runs as written: the first tutorial's spider,
served as the project the tutorial names, is scheduled with the
tutorial's own schedule.json parameters against the local bookshop, and
what it says listjobs.json, jobstats.json and the items file give is
checked."""

import json
import re
import shlex
import threading
import time
import urllib.parse
import urllib.request
from pathlib import Path

from docs_shop import Shop
from local_server import serve

from netweir import _serve

DOCS = Path(__file__).resolve().parents[1] / "docs"
DOC = DOCS / "tutorial-serve.md"
REAL = "https://books.toscrape.com/"


def call(url, data=None):
    body = urllib.parse.urlencode(data, doseq=True).encode() if data is not None else None
    with urllib.request.urlopen(urllib.request.Request(url, data=body), timeout=30) as r:
        return json.loads(r.read()) if "json" in r.headers["Content-Type"] else r.read().decode()


def curl_posts(text: str) -> list[tuple[str, dict]]:
    """Each `curl URL -d K=V ...` in the tutorial's shell blocks: path and form."""
    found = []
    for block in re.findall(r"```shell\n(.*?)```", text, re.S):
        for command in block.replace("\\\n", " ").splitlines():
            words = shlex.split(command)
            if words[:1] != ["curl"] or "-d" not in words:
                continue
            form: dict[str, list[str]] = {}
            for flag, pair in zip(words, words[1:], strict=False):
                if flag == "-d":
                    key, value = pair.split("=", 1)
                    form.setdefault(key, []).append(value)
            found.append((urllib.parse.urlsplit(words[1]).path, form))
    return found


def test_the_tutorials_job_runs_and_its_items_and_stats_are_what_it_says(tmp_path):
    text = DOC.read_text(encoding="utf-8")
    assert "netweir serve --project shop=books.py" in text
    path, form = curl_posts(text)[0]
    assert path == "/schedule.json" and form["jobid"] == ["first"]

    shop = serve(Shop)
    site = f"http://127.0.0.1:{shop[0].server_address[1]}/"
    spider = re.findall(
        r"```python\n(# books\.py\n.*?)```",
        (DOCS / "tutorial-first-spider.md").read_text(encoding="utf-8"),
        re.S,
    )[-1]
    (tmp_path / "books.py").write_text(spider.replace(REAL, site), encoding="utf-8")
    service = _serve.Service(tmp_path / "netweir-serve", {"shop": tmp_path / "books.py"})
    service.start()
    server = _serve.server(service, "127.0.0.1", 0)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    base = f"http://127.0.0.1:{server.server_port}"
    try:
        answer = call(base + path, form)
        assert (answer["status"], answer["jobid"]) == ("ok", "first")
        deadline = time.monotonic() + 120
        while not (jobs := call(base + "/listjobs.json?project=shop"))["finished"]:
            assert time.monotonic() < deadline, "the job didn't finish"
            time.sleep(0.1)
        entry = jobs["finished"][0]
        assert entry["outcome"] == "finished"
        assert entry["items_url"] == "/items/shop/Books/first.jl"
        assert f'"items_url": "{entry["items_url"]}"' in text
        assert f'"log_url": "{entry["log_url"]}"' in text
        stats = call(base + "/jobstats.json?job=first")["stats"]
        assert (stats["items"], stats["finish_reason"]) == (100, "max_items")
        assert '"items": 100' in text and '"finish_reason": "max_items"' in text
        items = call(base + entry["items_url"]).splitlines()
        assert len(items) == 100
        assert set(json.loads(items[0])) == {"title", "price", "upc", "stock", "url"}
    finally:
        server.shutdown()
        server.server_close()
        service.stop()
        for s in shop:
            s.shutdown()
            s.server_close()


def test_the_cancel_and_carry_on_commands_name_one_job_and_a_checkpoint():
    posts = curl_posts(DOC.read_text(encoding="utf-8"))
    (sched_path, sched), (cancel_path, cancel) = posts[1], posts[2]
    assert (sched_path, cancel_path) == ("/schedule.json", "/cancel.json")
    assert sched["setting"] == ["checkpoint=books"] and cancel["job"] == sched["jobid"]
