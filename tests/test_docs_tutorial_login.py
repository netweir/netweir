# SPDX-License-Identifier: AGPL-3.0-only
# Copyright 2026 James Conway and the Netweir contributors
"""docs/tutorial-login.md runs as written: each file it shows (a code
block starting "# name.py") runs against a local copy of
quotes.toscrape.com's login (tests/docs_quotes.py), and what it says it
prints, or saves, is checked."""

import json
import re
import runpy
from pathlib import Path
from urllib.parse import urlsplit

import pytest
from docs_quotes import QUOTES, Quotes
from local_server import serve

from netweir import _cli

DOC = Path(__file__).resolve().parents[1] / "docs" / "tutorial-login.md"
REAL = "https://quotes.toscrape.com/"


@pytest.fixture(scope="module")
def site():
    servers = serve(Quotes)
    yield f"http://127.0.0.1:{servers[0].server_address[1]}/"
    for s in servers:
        s.shutdown()
        s.server_close()


def files() -> dict[str, str]:
    text = DOC.read_text(encoding="utf-8")
    found = re.findall(r"```python\n# (\w+\.py)\n(.*?)```", text, re.S)
    return {name: body for name, body in found}


def run(tmp_path, name: str, site: str, capsys) -> str:
    path = tmp_path / name
    path.write_text(files()[name].replace(REAL, site), encoding="utf-8")
    runpy.run_path(str(path), run_name="__main__")
    return capsys.readouterr().out


def test_the_tutorial_shows_its_three_files_and_what_they_print():
    assert set(files()) == {"goodreads.py", "later.py", "quotes.py"}
    text = DOC.read_text(encoding="utf-8")
    assert f"```\n{QUOTES} Goodreads links\n```" in text
    assert "```\nlogged in\n```" in text


def test_logging_in_finds_every_goodreads_link_and_saves_the_login(
    tmp_path, site, monkeypatch, capsys
):
    monkeypatch.chdir(tmp_path)
    assert run(tmp_path, "goodreads.py", site, capsys) == f"{QUOTES} Goodreads links\n"
    assert (tmp_path / "state.json").exists()
    # and the saved login starts the next client logged in
    assert run(tmp_path, "later.py", site, capsys) == "logged in\n"


def test_without_the_saved_login_the_next_client_is_logged_out(tmp_path, site, monkeypatch, capsys):
    monkeypatch.chdir(tmp_path)
    (tmp_path / "state.json").write_text('{"cookies": [], "origins": []}')
    assert run(tmp_path, "later.py", site, capsys) == "logged out\n"


def test_the_spider_logs_in_and_reads_every_quote(tmp_path, site):
    code = files()["quotes.py"].replace(REAL, site)
    (tmp_path / "quotes.py").write_text(code, encoding="utf-8")
    out = tmp_path / "quotes.jsonl"
    assert _cli.main(["crawl", str(tmp_path / "quotes.py"), "-o", str(out)]) == 0
    items = [json.loads(line) for line in out.read_text().splitlines()]
    assert len(items) == QUOTES
    assert all(urlsplit(i["goodreads"] or "").hostname == "goodreads.com" for i in items)
