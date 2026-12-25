# SPDX-License-Identifier: AGPL-3.0-only
# Copyright 2026 James Conway and the Netweir contributors
"""The Python API reference in docs/api-*.md is generated from the package
(its __all__, docstrings and the _native.pyi stub), so a public name added,
removed or changed without its page fails here. Rewrite the pages with
`python scripts/gen_api_docs.py`."""

import importlib.util
from pathlib import Path

import pytest

import netweir

ROOT = Path(__file__).resolve().parents[1]
spec = importlib.util.spec_from_file_location("gen_api_docs", ROOT / "scripts" / "gen_api_docs.py")
gen = importlib.util.module_from_spec(spec)
spec.loader.exec_module(gen)


def test_every_public_name_is_on_exactly_one_page():
    placed = [name for names in gen.AREAS.values() for name in names]
    assert sorted(placed) == sorted(netweir.__all__)
    assert len(placed) == len(set(placed))


@pytest.mark.parametrize("area", sorted(gen.AREAS))
def test_page_matches_the_package(area):
    path = ROOT / "docs" / f"api-{area}.md"
    assert path.exists(), f"no page for {area}; run scripts/gen_api_docs.py"
    assert path.read_text(encoding="utf-8") == gen.render(area), (
        f"docs/api-{area}.md is out of date; run scripts/gen_api_docs.py"
    )


def test_every_public_name_says_what_it_is():
    missing = [name for name in netweir.__all__ if not gen.describe(name)]
    assert not missing, f"no docstring (or entry in gen_api_docs.NOTES) for {missing}"


def test_a_native_method_takes_its_signature_from_the_stub():
    # BrowserPage is native; the stub is where its parameters are named.
    assert "max_length" in gen.signature(netweir.BrowserPage, "content")
