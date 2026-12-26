# SPDX-License-Identifier: AGPL-3.0-only
# Copyright 2026 James Conway and the Netweir contributors
"""docs/tutorial-javascript.md runs as written, against the local copy of
quotes.toscrape.com's JavaScript pages in tests/docs_quotes.py: a plain
fetch finds no quotes, and the spider that reads the page's `var data`
gets all 100. The browser spider is run by test_crawl_browser.py, with
the other tests that need Chrome."""

import json
import re
from pathlib import Path

import pytest
from docs_quotes import QUOTES, Quotes
from local_server import serve

import netweir
from netweir import _cli

DOC = Path(__file__).resolve().parents[1] / "docs" / "tutorial-javascript.md"
REAL = "https://quotes.toscrape.com/"


def files() -> dict[str, str]:
    text = DOC.read_text(encoding="utf-8")
    return dict(re.findall(r"```python\n# (\w+\.py)\n(.*?)```", text, re.S))


@pytest.fixture(scope="module")
def site():
    servers = serve(Quotes)
    yield f"http://127.0.0.1:{servers[0].server_address[1]}/"
    for s in servers:
        s.shutdown()
        s.server_close()


def test_the_tutorial_shows_both_spiders():
    assert set(files()) == {"quotes_data.py", "quotes_browser.py"}


def test_a_plain_fetch_finds_no_quotes(site):
    text = DOC.read_text(encoding="utf-8")
    assert 'page.css("div.quote")' in text and "```\n0\n```" in text
    assert len(netweir.get(site + "js/").css("div.quote")) == 0


def test_reading_the_scripts_data_gets_every_quote(tmp_path, site):
    (tmp_path / "quotes.py").write_text(
        files()["quotes_data.py"].replace(REAL, site), encoding="utf-8"
    )
    out = tmp_path / "quotes.jsonl"
    assert _cli.main(["crawl", str(tmp_path / "quotes.py"), "-o", str(out)]) == 0
    items = [json.loads(line) for line in out.read_text(encoding="utf-8").splitlines()]
    assert len(items) == QUOTES
    assert {i["author"] for i in items} == {f"Author {n}" for n in range(1, QUOTES + 1)}
