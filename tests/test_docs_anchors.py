# SPDX-License-Identifier: AGPL-3.0-only
# Copyright 2026 James Conway and the Netweir contributors
"""Every link in docs/ to a section (`page.md#section`, or `#section` on
the same page) names a heading that page has, slugged as GitHub and
docs.netweir.com slug them. A section renamed or moved to another page
fails here rather than leaving links that land at the top of a page."""

import re
from pathlib import Path

import pytest

DOCS = Path(__file__).resolve().parents[1] / "docs"
PAGES = sorted(DOCS.glob("*.md"))


def slug(heading: str) -> str:
    """github-slugger's rule: lower case, drop what isn't a word character,
    a space or a hyphen, then spaces become hyphens."""
    text = re.sub(r"\[([^\]]*)\]\([^)]*\)", r"\1", heading)  # a link's text
    text = text.replace("`", "").strip().lower()
    text = re.sub(r"[^\w\- ]", "", text)
    return text.replace(" ", "-")


def anchors(page: Path) -> set[str]:
    """The ids a page's headings get, with -1, -2 for repeats."""
    text = re.sub(r"```.*?```", "", page.read_text(encoding="utf-8"), flags=re.S)
    seen: dict[str, int] = {}
    found = set()
    for heading in re.findall(r"^#{1,6} +(.+?) *#*$", text, re.M):
        base = slug(heading)
        n = seen.get(base, 0)
        seen[base] = n + 1
        found.add(base if n == 0 else f"{base}-{n}")
    return found


def links(page: Path) -> list[tuple[str, str]]:
    """(target page name, anchor) for each section link outside code."""
    text = re.sub(r"```.*?```", "", page.read_text(encoding="utf-8"), flags=re.S)
    text = re.sub(r"`[^`\n]*`", "", text)
    out = []
    for target, anchor in re.findall(r"\]\(([\w.-]*\.md|)#([^)\s]+)\)", text):
        out.append((target or page.name, anchor))
    return out


def test_the_slugs_match_githubs():
    assert slug("Coming from `scrapy-deltafetch`") == "coming-from-scrapy-deltafetch"
    assert slug("Or keep Scrapy, and fetch with Netweir") == "or-keep-scrapy-and-fetch-with-netweir"
    assert slug("From outside: a metrics endpoint for Prometheus") == (
        "from-outside-a-metrics-endpoint-for-prometheus"
    )


@pytest.mark.parametrize("page", PAGES, ids=lambda p: p.name)
def test_every_section_link_lands_on_a_heading(page):
    names = {p.name for p in PAGES}
    broken = [
        f"{target}#{anchor}"
        for target, anchor in links(page)
        if target in names and anchor not in anchors(DOCS / target)
    ]
    assert not broken, f"{page.name} links to sections that aren't there: {broken}"
