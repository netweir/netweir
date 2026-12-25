# SPDX-License-Identifier: AGPL-3.0-only
# Copyright 2026 James Conway and the Netweir contributors
"""The tutorials in docs/ run as written: each spider file they show
(a code block starting "# books.py") is run against a local copy of the
shop they use (tests/docs_shop.py), and the counts they promise are
checked. A tutorial that drifts from the library fails here."""

import json
import re
from pathlib import Path

import pytest
from docs_shop import BOOKS, Shop
from local_server import serve

import netweir
from netweir import _cli

DOCS = Path(__file__).resolve().parents[1] / "docs"
REAL = "https://books.toscrape.com/"


@pytest.fixture(scope="module")
def shop():
    servers = serve(Shop)
    yield f"http://127.0.0.1:{servers[0].server_address[1]}/"
    for s in servers:
        s.shutdown()
        s.server_close()


def spider_files(name: str) -> list[str]:
    """The spider files a tutorial shows, in order."""
    text = (DOCS / name).read_text()
    blocks = re.findall(r"```python\n(# books\.py\n.*?)```", text, re.S)
    assert blocks, f"{name} shows no spider file"
    return blocks


def crawl(tmp_path, code: str, shop: str, *args: str) -> list[dict]:
    (tmp_path / "books.py").write_text(code.replace(REAL, shop))
    out = tmp_path / "books.jsonl"
    status = _cli.main(["crawl", str(tmp_path / "books.py"), "-o", str(out), *args])
    assert status == 0
    return [json.loads(line) for line in out.read_text().splitlines()]


def test_the_prompt_finds_what_the_first_tutorial_says(shop):
    page = netweir.get(shop)
    assert len(page.css("article.product_pod h3 a::attr(title)").getall()) == 20
    assert page.css("li.next a::attr(href)").get() == "catalogue/page-2.html"


def test_the_first_spider_saves_every_book(tmp_path, shop, monkeypatch):
    monkeypatch.chdir(tmp_path)
    listing, books = spider_files("tutorial-first-spider.md")
    items = crawl(tmp_path, listing, shop)
    assert len(items) == BOOKS and all(item["title"] and item["price"] for item in items)
    items = crawl(tmp_path, books, shop)
    assert len(items) == BOOKS
    assert all(item["upc"] and item["stock"] > 0 for item in items)
    assert len({item["url"] for item in items}) == BOOKS


def test_a_checkpointed_crawl_picks_up_where_it_stopped(tmp_path, shop, monkeypatch):
    monkeypatch.chdir(tmp_path)
    books = spider_files("tutorial-first-spider.md")[-1]
    first = crawl(tmp_path, books, shop, "-s", "checkpoint=crawls/books", "-s", "max_items=300")
    assert len(first) == 300
    both = crawl(tmp_path, books, shop, "-s", "checkpoint=crawls/books")
    assert len(both) == BOOKS
    assert len({item["url"] for item in both}) == BOOKS
