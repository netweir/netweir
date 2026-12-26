# SPDX-License-Identifier: AGPL-3.0-only
# Copyright 2026 James Conway and the Netweir contributors
"""docs/migrate-scrapy.md's spider, both ways: the Scrapy version and the
Netweir port it shows run against the same local shop (tests/docs_shop.py)
and must collect the same books."""

import json
import re
import subprocess
import sys
from pathlib import Path

import pytest
from docs_shop import BOOKS, Shop
from local_server import serve

from netweir import _cli

DOCS = Path(__file__).resolve().parents[1] / "docs"
REAL = "https://books.toscrape.com/"

pytest.importorskip("scrapy")


@pytest.fixture(scope="module")
def shop():
    servers = serve(Shop)
    yield f"http://127.0.0.1:{servers[0].server_address[1]}/"
    for s in servers:
        s.shutdown()
        s.server_close()


def block(name: str) -> str:
    text = (DOCS / "migrate-scrapy.md").read_text(encoding="utf-8")
    found = re.search(rf"```python\n(# {re.escape(name)}\n.*?)```", text, re.S)
    assert found, f"migrate-scrapy.md has no {name}"
    return found[1]


def books(path: Path) -> set[tuple[str, str]]:
    return {
        (b["title"], b["price"])
        for b in map(json.loads, path.read_text(encoding="utf-8").splitlines())
    }


def test_the_scrapy_spider_and_its_port_collect_the_same_books(tmp_path, shop, monkeypatch):
    monkeypatch.chdir(tmp_path)
    (tmp_path / "scrapy_books.py").write_text(
        block("scrapy_books.py").replace(REAL, shop), encoding="utf-8"
    )
    (tmp_path / "netweir_books.py").write_text(
        block("netweir_books.py").replace(REAL, shop), encoding="utf-8"
    )
    done = subprocess.run(
        [sys.executable, "-m", "scrapy", "runspider", "scrapy_books.py", "-o", "scrapy.jsonl", "--loglevel", "ERROR"],
        capture_output=True, text=True, timeout=300, cwd=tmp_path,
    )  # fmt: skip
    assert done.returncode == 0, done.stderr[-2000:]
    assert _cli.main(["crawl", "netweir_books.py", "-o", "netweir.jsonl"]) == 0
    scrapy_books, netweir_books = (
        books(tmp_path / "scrapy.jsonl"),
        books(tmp_path / "netweir.jsonl"),
    )
    assert len(netweir_books) == BOOKS
    assert netweir_books == scrapy_books
