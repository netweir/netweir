# SPDX-License-Identifier: AGPL-3.0-only
# Copyright 2026 James Conway and the Netweir contributors
"""docs/migrate-scrapling.md's spider, both ways, against the local shop
(tests/docs_shop.py): the Netweir port collects every book, and when
Scrapling is installed, its version collects the same ones."""

import json
import re
import subprocess
import sys
from pathlib import Path

import pytest
from docs_shop import BOOKS, Shop
from local_server import serve

from netweir import _cli

DOC = Path(__file__).resolve().parents[1] / "docs" / "migrate-scrapling.md"
REAL = "https://books.toscrape.com/"


@pytest.fixture(scope="module")
def shop():
    servers = serve(Shop)
    yield f"http://127.0.0.1:{servers[0].server_address[1]}/"
    for s in servers:
        s.shutdown()
        s.server_close()


def block(name: str) -> str:
    text = DOC.read_text(encoding="utf-8")
    found = re.search(rf"```python\n(# {re.escape(name)}\n.*?)```", text, re.S)
    assert found, f"migrate-scrapling.md has no {name}"
    return found[1]


def books(path: Path) -> set[tuple[str, str]]:
    lines = path.read_text(encoding="utf-8").splitlines()
    return {(b["title"], b["price"]) for b in map(json.loads, lines)}


def netweir_books(tmp_path, shop) -> set[tuple[str, str]]:
    spider = tmp_path / "netweir_books.py"
    spider.write_text(block("netweir_books.py").replace(REAL, shop), encoding="utf-8")
    out = tmp_path / "netweir.jsonl"
    assert _cli.main(["crawl", str(spider), "-o", str(out)]) == 0
    return books(out)


def test_the_netweir_port_collects_every_book(tmp_path, shop):
    assert len(netweir_books(tmp_path, shop)) == BOOKS


def test_the_scrapling_spider_collects_the_same_books(tmp_path, shop):
    pytest.importorskip("scrapling")
    (tmp_path / "scrapling_books.py").write_text(
        block("scrapling_books.py").replace(REAL, shop), encoding="utf-8"
    )
    done = subprocess.run(
        [sys.executable, "scrapling_books.py"],
        capture_output=True,
        text=True,
        timeout=300,
        cwd=tmp_path,
    )
    assert done.returncode == 0, done.stderr[-2000:]
    assert books(tmp_path / "books.jsonl") == netweir_books(tmp_path, shop)
