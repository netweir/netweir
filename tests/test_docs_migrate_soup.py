# SPDX-License-Identifier: AGPL-3.0-only
# Copyright 2026 James Conway and the Netweir contributors
"""docs/migrate-beautiful-soup.md's script, both ways: the requests and
Beautiful Soup version and the Netweir one it shows read the same page of
the local shop (tests/docs_shop.py) and must find the same books."""

import re
from pathlib import Path

import pytest
from docs_shop import PER_PAGE, Shop
from local_server import serve

DOCS = Path(__file__).resolve().parents[1] / "docs"
REAL = "https://books.toscrape.com/"


@pytest.fixture(scope="module")
def shop():
    servers = serve(Shop)
    yield f"http://127.0.0.1:{servers[0].server_address[1]}/"
    for s in servers:
        s.shutdown()
        s.server_close()


def run(name: str, shop: str) -> list:
    text = (DOCS / "migrate-beautiful-soup.md").read_text(encoding="utf-8")
    found = re.search(rf"```python\n(# {re.escape(name)}\n.*?)```", text, re.S)
    assert found, f"migrate-beautiful-soup.md has no {name}"
    scope: dict = {}
    exec(compile(found[1].replace(REAL, shop), name, "exec"), scope)
    return scope["books"]


def test_the_netweir_script_finds_every_book_on_the_page(shop):
    books = run("netweir_books.py", shop)
    assert len(books) == PER_PAGE and all(title and price.startswith("£") for title, price in books)


def test_both_scripts_find_the_same_books(shop):
    pytest.importorskip("bs4")
    pytest.importorskip("requests")
    assert run("soup_books.py", shop) == run("netweir_books.py", shop)
