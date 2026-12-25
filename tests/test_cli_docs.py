# SPDX-License-Identifier: AGPL-3.0-only
# Copyright 2026 James Conway and the Netweir contributors
"""The CLI reference pages in docs/ are generated from the parser, so an
option added, removed or reworded without its page fails here. Rewrite them
with `python scripts/gen_cli_docs.py`."""

import importlib.util
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[1]
spec = importlib.util.spec_from_file_location("gen_cli_docs", ROOT / "scripts" / "gen_cli_docs.py")
gen = importlib.util.module_from_spec(spec)
spec.loader.exec_module(gen)


def test_every_command_has_a_page():
    assert set(gen.commands()) == {
        "crawl", "queue", "fetch", "extract", "view", "shell", "install", "serve",
        "mcp", "startproject", "genspider", "list", "check", "parse", "version",
    }  # fmt: skip


@pytest.mark.parametrize("command", sorted(gen.commands()))
def test_page_matches_the_parser(command):
    path = ROOT / "docs" / f"cli-{command}.md"
    assert path.exists(), f"no page for `netweir {command}`; run scripts/gen_cli_docs.py"
    assert path.read_text(encoding="utf-8") == gen.render(
        command, path.read_text(encoding="utf-8")
    ), f"docs/cli-{command}.md is out of date; run scripts/gen_cli_docs.py"


def test_a_new_option_changes_the_page():
    parser = gen.build_parser()
    before = gen.render("fetch", "", parser=parser)
    gen.subparser(parser, "fetch").add_argument("--brand-new", help="a test option")
    after = gen.render("fetch", "", parser=parser)
    assert "--brand-new" in after and before != after


def test_the_hand_written_part_is_kept():
    page = gen.render("version", "")
    edited = page.replace(gen.HAND_START + "\n", gen.HAND_START + "\nA note kept by hand.\n")
    assert "A note kept by hand." in gen.render("version", edited)


def test_no_secret_from_the_environment_reaches_a_page(monkeypatch):
    # serve's credentials come from NETWEIR_SERVE_* when the flags are left
    # out; whoever generates the pages may well have them set.
    monkeypatch.setenv("NETWEIR_SERVE_USERNAME", "builder-user")
    monkeypatch.setenv("NETWEIR_SERVE_PASSWORD", "builder-secret")
    page = gen.render("serve", "")
    assert "builder-secret" not in page and "builder-user" not in page


def test_no_default_is_shown_for_a_secret():
    parser = gen.build_parser()
    for command in gen.commands(parser):
        for action in gen.subparser(parser, command)._actions:
            if any(word in action.dest for word in ("password", "token", "secret")):
                assert action.default is None, f"{command} --{action.dest} has a default"
