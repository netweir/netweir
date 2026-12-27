# SPDX-License-Identifier: AGPL-3.0-only
# Copyright 2026 James Conway and the Netweir contributors
"""docs/tutorial-blocks.md runs as written: its guarded.py serves on a
free port, a plain fetch is turned away as the tutorial says, and its
spider gets nowhere over HTTP. The same spider with browser="on_block"
is run by test_crawl_browser.py, with the other tests that need Chrome."""

import json
import re
import runpy
from pathlib import Path

import pytest
from local_server import serve

import netweir
from netweir import _cli

DOC = Path(__file__).resolve().parents[1] / "docs" / "tutorial-blocks.md"
REAL = "http://127.0.0.1:8000/"
# Shorter waits between tries than a real crawl wants, so the test is
# quick; what's counted is the same.
QUICK = ["-s", "backoff_base=0.01", "-s", "backoff_max=0.05", "-s", "throttle=false"]


def files() -> dict[str, str]:
    text = DOC.read_text(encoding="utf-8")
    return dict(re.findall(r"```python\n# (\w+\.py)\n(.*?)```", text, re.S))


def guarded_site(tmp_path):
    """guarded.py's handler, served on a free port: its base URL and servers."""
    (tmp_path / "guarded.py").write_text(files()["guarded.py"], encoding="utf-8")
    shop = runpy.run_path(str(tmp_path / "guarded.py"))["Shop"]
    shop.log_message = lambda *args: None
    servers = serve(shop)
    return f"http://127.0.0.1:{servers[0].server_address[1]}/", servers


def crawl(tmp_path, site, *extra) -> tuple[list[dict], dict]:
    """Runs the tutorial's shop.py against `site`: its items and stats."""
    (tmp_path / "shop.py").write_text(files()["shop.py"].replace(REAL, site), encoding="utf-8")
    out, stats = tmp_path / "items.jsonl", tmp_path / "stats.json"
    args = ["crawl", str(tmp_path / "shop.py"), "-o", str(out), "--stats", str(stats)]
    assert _cli.main([*args, *QUICK, *extra]) == 0
    items = [json.loads(line) for line in out.read_text(encoding="utf-8").splitlines()]
    return items, json.loads(stats.read_text(encoding="utf-8"))


@pytest.fixture
def site(tmp_path):
    base, servers = guarded_site(tmp_path)
    yield base
    for s in servers:
        s.shutdown()
        s.server_close()


def test_the_tutorial_shows_the_server_and_the_spider():
    assert set(files()) == {"guarded.py", "shop.py"}


def test_a_plain_fetch_is_turned_away_as_the_tutorial_says(site):
    text = DOC.read_text(encoding="utf-8")
    with pytest.raises(netweir.Blocked) as caught:
        netweir.get(site)
    printed = f"{caught.value.vendor} {caught.value.kind}"
    assert printed == "cloudflare challenge" and f"```\n{printed}\n```" in text
    page = netweir.get(site, raise_on_block=False)
    printed = f"{page.status} {page.outcome} {page.blocked}"
    assert printed == "403 blocked cloudflare" and f"```\n{printed}\n```" in text


def test_over_http_the_crawl_gets_nowhere(tmp_path, site):
    items, stats = crawl(tmp_path, site)
    assert items == []
    numbers = (stats["retries"], stats["blocked"], stats["sessions_replaced"])
    assert numbers == (3, 4, 3)
    assert "retries 3, blocked 4, sessions_replaced 3" in DOC.read_text(encoding="utf-8")
