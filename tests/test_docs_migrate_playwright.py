# SPDX-License-Identifier: AGPL-3.0-only
# Copyright 2026 James Conway and the Netweir contributors
"""docs/migrate-playwright.md runs as written, against the local copy of
quotes.toscrape.com's JavaScript pages in tests/docs_quotes.py. The
Netweir script needs Chrome, so test_crawl_browser.py runs it; the
Playwright one runs here when Playwright and its Chromium are installed,
and both print the same count."""

import re
import runpy
from pathlib import Path

import pytest
from docs_quotes import PER_PAGE, QUOTES, Quotes
from local_server import serve

import netweir

DOC = Path(__file__).resolve().parents[1] / "docs" / "migrate-playwright.md"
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


def run(tmp_path, name, site, capsys, replace=()) -> str:
    code = files()[name].replace(REAL, site)
    for old, new in replace:
        code = code.replace(old, new)
    (tmp_path / name).write_text(code, encoding="utf-8")
    runpy.run_path(str(tmp_path / name), run_name="__main__")
    return capsys.readouterr().out


def test_the_guide_shows_both_scripts_and_what_they_print():
    assert set(files()) == {"quotes_playwright.py", "quotes_netweir.py"}
    assert f"```\n{QUOTES} quotes\n```" in DOC.read_text(encoding="utf-8")


def test_the_data_is_in_the_page_without_a_browser(site):
    text = DOC.read_text(encoding="utf-8")
    assert 'quotes = page.js_data("data")' in text
    quotes = netweir.get(site + "js/").js_data("data")
    assert len(quotes) == PER_PAGE and quotes[0]["author"]["name"] == "Author 1"


def test_the_playwright_script_prints_the_same_count(tmp_path, site, capsys):
    pytest.importorskip("playwright")
    try:
        out = run(tmp_path, "quotes_playwright.py", site, capsys)
    except Exception as e:  # Playwright without its Chromium installed
        if "Executable doesn't exist" in str(e):
            pytest.skip("Playwright's Chromium isn't installed")
        raise
    assert out == f"{QUOTES} quotes\n"
