# SPDX-License-Identifier: AGPL-3.0-only
# Copyright 2026 James Conway and the Netweir contributors
"""Crawl templates: a whole shop, blog or jobs board from a URL, with the
strategies that decide how far the crawl goes."""

import json
import threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

import pytest

import netweir
from netweir._cli import main

MENU = """<header><nav class="main"><a href="/">Home</a><a href="/c/lamps">Lamps</a>
<a href="/c/rugs">Rugs</a><a href="/login">Sign in</a></nav></header>"""


def card(slug):
    return (
        f'<li class="card"><a href="/p/{slug}"><h3>{slug.title()}</h3></a>'
        f'<span class="price">£{len(slug)}.99</span></li>'
    )


def grid(*slugs):
    return '<ul class="grid">' + "".join(card(s) for s in slugs) + "</ul>"


PRODUCT = """<script type="application/ld+json">{{"@context": "https://schema.org",
"@type": "Product", "name": "{name}", "offers": {{"@type": "Offer", "price": "9.99",
"priceCurrency": "GBP"}}}}</script><h1>{name}</h1>"""

ARTICLE = """<script type="application/ld+json">{{"@context": "https://schema.org",
"@type": "BlogPosting", "headline": "{name}", "datePublished": "2026-10-01",
"author": {{"@type": "Person", "name": "Ann"}}}}</script>
<article><h1>{name}</h1><p>{text}</p></article>"""

JOB = """<script type="application/ld+json">{{"@context": "https://schema.org",
"@type": "JobPosting", "title": "{name}", "datePosted": "2026-10-01",
"hiringOrganization": {{"@type": "Organization", "name": "Lumo"}},
"jobLocation": {{"@type": "Place", "address": "Leeds"}}}}</script><h1>{name}</h1>"""

PAGES = {
    "/": MENU
    + '<main><h1>Welcome</h1><p>Light for every room. <a href="/about">About us</a></p></main>',
    "/about": MENU + '<h1>About</h1><p>We sell lamps, and one <a href="/p/hidden">secret</a>.</p>',
    "/c/lamps": MENU
    + '<h1>Lamps</h1><ul class="subcategories"><li><a href="/c/lamps/desk">Desk lamps</a></li></ul>'
    + grid("arc", "dome", "clip")
    + '<a rel="next" href="/c/lamps?page=2">Next</a>',
    "/c/lamps?page=2": MENU + "<h1>Lamps</h1>" + grid("orb", "cone", "drum"),
    "/c/lamps/desk": MENU + "<h1>Desk lamps</h1>" + grid("desk-one", "desk-two", "desk-three"),
    "/c/rugs": MENU + "<h1>Rugs</h1>" + grid("jute", "wool", "silk"),
    "/blog": "<h1>Journal</h1>"
    + "".join(
        f'<article><h2><a href="/blog/{s}">{s.title()}</a></h2>'
        f'<time datetime="2026-10-0{i}">{i} Oct</time></article>'
        for i, s in enumerate(["winter", "rooms", "reading"], 1)
    ),
    "/jobs": '<h1>Jobs</h1><ul class="jobs">'
    + "".join(
        f'<li class="job"><h3><a href="/jobs/{s}">{s.title()}</a></h3><span>Leeds</span>'
        f'<span class="salary">£25,000 a year</span><time datetime="2026-10-0{i}">{i} Oct</time></li>'
        for i, s in enumerate(["baker", "driver", "gardener"], 1)
    )
    + "</ul>",
}


DOC = """<html><head><title>{title} - Lumo docs</title></head><body>
<nav><a href="/docs/">Docs</a> <a href="/docs/install">Install</a>
<a href="/docs/api/">API</a> <a href="/blog">Blog</a></nav>
<main><h1>{title}</h1><p>{text}</p><h2>Details</h2><p>{text}</p></main></body></html>"""

DOCS = {
    "/docs/": "Overview",
    "/docs/install": "Install",
    "/docs/api/": "API",
    "/docs/api/get": "Get",
}


def body(path):
    if path in DOCS:
        title = DOCS[path]
        page = DOC.format(title=title, text=f"How {title.lower()} works, step by step. " * 8)
        if path == "/docs/api/":
            page = page.replace("</main>", '<a href="/docs/api/get">get()</a></main>')
        return page
    if path in PAGES:
        return PAGES[path]
    if path.startswith("/p/"):
        return PRODUCT.format(name=path[3:])
    if path.startswith("/blog/"):
        return ARTICLE.format(name=path[6:].title(), text="Words. " * 60)
    if path.startswith("/jobs/"):
        return JOB.format(name=path[6:].title())
    return None


class Handler(BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"

    def log_message(self, *args):
        pass

    def do_GET(self):
        if self.path == "/docs":
            self.send_response(301)
            self.send_header("Location", "/docs/")
            self.send_header("Content-Length", "0")
            self.end_headers()
            return
        found = body(self.path)
        data = (found or "missing").encode()
        self.send_response(200 if found else 404)
        self.send_header("Content-Type", "text/html; charset=utf-8")
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)


@pytest.fixture(scope="module")
def base():
    server = ThreadingHTTPServer(("127.0.0.1", 0), Handler)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    yield f"http://127.0.0.1:{server.server_port}"
    server.shutdown()
    server.server_close()


QUIET = netweir.Settings(throttle=False, start_delay=0, obey_robots=False, obey_tdmrep=False)


def run(template, url, strategy=None, **attrs):
    found = []

    class Crawl(template):
        start_urls = [url]
        pipelines = [lambda i: found.append(i) or i]
        settings = QUIET

    for name, value in attrs.items():
        setattr(Crawl, name, value)
    if strategy is not None:
        Crawl.strategy = strategy
    Crawl().run()
    return found


def names(items, field="name"):
    return sorted(i[field] for i in items)


LAMPS = ["arc", "clip", "cone", "desk-one", "desk-three", "desk-two", "dome", "drum", "orb"]
RUGS = ["jute", "silk", "wool"]


def test_navigation_follows_sub_categories_and_pages(base):
    items = run(netweir.templates.Ecommerce, f"{base}/c/lamps", "navigation")
    assert names(items) == LAMPS
    assert all(i["price"] == "9.99" for i in items)


def test_pagination_only_stays_on_the_start_listing(base):
    items = run(netweir.templates.Ecommerce, f"{base}/c/lamps", "pagination_only")
    assert names(items) == ["arc", "clip", "cone", "dome", "drum", "orb"]


def test_direct_item_reads_only_the_start_urls(base):
    items = run(netweir.templates.Ecommerce, f"{base}/p/arc", "direct_item")
    assert names(items) == ["arc"]


def test_navigation_from_a_home_page_takes_its_menu(base):
    items = run(netweir.templates.Ecommerce, f"{base}/", "navigation")
    assert names(items) == sorted(LAMPS + RUGS)


def test_full_finds_products_off_the_listings_once_each(base):
    items = run(netweir.templates.Ecommerce, f"{base}/", "full")
    assert names(items) == sorted([*LAMPS, *RUGS, "hidden"])


def test_automatic_is_full_from_a_home_page_and_navigation_elsewhere(base):
    assert "hidden" in names(run(netweir.templates.Ecommerce, f"{base}/"))
    assert names(run(netweir.templates.Ecommerce, f"{base}/c/lamps")) == LAMPS


def test_a_subclass_can_pin_a_field(base):
    class Named(netweir.auto.Product):
        name = netweir.css("h1")

    items = run(netweir.templates.Ecommerce, f"{base}/c/rugs", "navigation", item=Named)
    assert names(items) == RUGS
    assert items[0]["metadata"]["sources"]["name"] == "css:h1"


def test_an_unknown_strategy_is_refused():
    class Crawl(netweir.templates.Ecommerce):
        start_urls = ["https://shop.example/"]
        strategy = "everything"

    with pytest.raises(ValueError, match="strategy"):
        Crawl().run()


def test_articles_and_jobs(base):
    articles = run(netweir.templates.Article, f"{base}/blog", "navigation")
    assert names(articles, "headline") == ["Reading", "Rooms", "Winter"]
    jobs = run(netweir.templates.Job, f"{base}/jobs", "navigation")
    assert names(jobs, "job_title") == ["Baker", "Driver", "Gardener"]


def test_crawl_command_runs_a_template(base, tmp_path):
    out = tmp_path / "out.jsonl"
    code = main(
        [
            "crawl",
            "ecommerce",
            "--url",
            f"{base}/c/lamps",
            "--strategy",
            "pagination_only",
            "-o",
            str(out),
            "-s",
            "obey_robots=false",
            "-s",
            "throttle=false",
            "-q",
        ]
    )
    assert code == 0
    rows = [json.loads(line) for line in out.read_text().splitlines()]
    assert sorted(r["name"] for r in rows) == ["arc", "clip", "cone", "dome", "drum", "orb"]


def test_crawl_command_needs_a_url_for_a_template(capsys):
    assert main(["crawl", "ecommerce"]) == 2
    assert "--url" in capsys.readouterr().err


def test_navigation_rules_are_checked_when_written():
    with pytest.raises(TypeError, match="navigation type"):
        netweir.Follow(navigation=netweir.auto.Product, part="items")
    with pytest.raises(ValueError, match="part="):
        netweir.Follow(navigation=netweir.auto.ProductNavigation, part="products")
    with pytest.raises(TypeError, match="one of them"):
        netweir.Follow("a", navigation=netweir.auto.ProductNavigation, part="items")
    with pytest.raises(TypeError, match="Item subclass"):
        netweir.Extract(dict)


def test_parse_shows_a_navigation_rules_links(base):
    from netweir._project import _rule_hits

    page = netweir.get(f"{base}/c/lamps")
    rule = netweir.Follow(navigation=netweir.auto.ProductNavigation, part="sub_categories")
    assert _rule_hits(rule, page) == [f"{base}/c/lamps/desk"]
    assert _rule_hits(netweir.Extract(netweir.auto.Product), page) == []


FAST = ["-s", "throttle=false", "-s", "start_delay=0", "-s", "obey_robots=false"]


def project(tmp_path, monkeypatch, text):
    monkeypatch.chdir(tmp_path)
    (tmp_path / "spiders").mkdir()
    (tmp_path / "spiders" / "shop.py").write_text(text, encoding="utf-8")


def test_parse_reads_a_template_subclass(base, tmp_path, monkeypatch, capsys):
    project(
        tmp_path,
        monkeypatch,
        "import netweir\n\n"
        "class Shop(netweir.templates.Ecommerce):\n"
        "    name = 'shop'\n"
        "    strategy = 'direct_item'\n"
        f"    url = '{base}/p/arc'\n",
    )
    assert main(["parse", "https://other.example/x", *FAST]) == 2
    capsys.readouterr()
    assert main(["parse", f"{base}/p/arc", "--spider", "shop", *FAST]) == 0
    assert "'name': 'arc'" in capsys.readouterr().out


def test_crawl_runs_a_template_beside_a_broken_project(base, tmp_path, monkeypatch):
    project(tmp_path, monkeypatch, "raise RuntimeError('broken')\n")
    out = tmp_path / "out.jsonl"
    argv = ["crawl", "ecommerce", "--url", f"{base}/p/arc", "--strategy", "direct_item"]
    assert main([*argv, "-o", str(out), *FAST, "-q"]) == 0
    assert len(out.read_text().splitlines()) == 1


def test_a_page_a_middleware_answers_gives_its_item(base):
    class Cache:
        async def process_request(self, request, spider):
            return netweir.get(request.url)

    items = run(netweir.templates.Ecommerce, f"{base}/p/arc", "direct_item", middlewares=[Cache()])
    assert names(items) == ["arc"]


def test_docs_crawls_the_docs_into_chunks(base):
    pages = run(netweir.templates.Docs, f"{base}/docs/")
    assert names(pages, "title") == [
        f"{t} - Lumo docs" for t in ("API", "Get", "Install", "Overview")
    ]
    install = next(p for p in pages if p["title"].startswith("Install"))
    assert [c["headings"] for c in install["chunks"]] == [["Install"], ["Install", "Details"]]
    assert install["chunks"][0]["url"] == f"{base}/docs/install"
    assert "Blog" not in json.dumps(install["chunks"]), "the main content only"


def test_docs_stays_under_the_start_directory_unless_full(base):
    api = run(netweir.templates.Docs, f"{base}/docs/api/")
    assert names(api, "title") == ["API - Lumo docs", "Get - Lumo docs"]
    one = run(netweir.templates.Docs, f"{base}/docs/install", "direct_item")
    assert names(one, "title") == ["Install - Lumo docs"]
    everything = run(netweir.templates.Docs, f"{base}/docs/api/", "full")
    assert "Overview - Lumo docs" in [p["title"] for p in everything]
    assert len(everything) > 4, "the blog too"


def test_docs_takes_only_its_own_strategies():
    class Crawl(netweir.templates.Docs):
        start_urls = ["https://docs.example/"]
        strategy = "navigation"

    with pytest.raises(ValueError, match="automatic, full or direct_item"):
        Crawl().run()


def test_crawl_command_runs_the_docs_template(base, tmp_path):
    out = tmp_path / "docs.jsonl"
    args = ["crawl", "docs", "--url", f"{base}/docs/api/", "-o", str(out)]
    code = main([*args, "-s", "obey_robots=false", "-s", "throttle=false", "-q"])
    assert code == 0
    rows = [json.loads(line) for line in out.read_text().splitlines()]
    assert sorted(r["title"] for r in rows) == ["API - Lumo docs", "Get - Lumo docs"]
    assert all(r["chunks"] for r in rows)


def test_docs_reads_a_start_url_without_its_slash_as_the_directory(base):
    pages = run(netweir.templates.Docs, f"{base}/docs")
    assert names(pages, "title") == [
        f"{t} - Lumo docs" for t in ("API", "Get", "Install", "Overview")
    ]
    upper = base.replace("http://127.0.0.1", "http://LOCALHOST")
    assert len(run(netweir.templates.Docs, f"{upper}/docs/api/")) == 2, "the host in any case"


def test_each_docs_row_says_which_page_it_came_from(base):
    pages = run(netweir.templates.Docs, f"{base}/docs/api/")
    assert sorted(p["url"] for p in pages) == [f"{base}/docs/api/", f"{base}/docs/api/get"]


def test_page_url_is_a_field_of_its_own(base):
    class Seen(netweir.Item):
        url = netweir.page_url()
        heading = netweir.css("h1::text")

    found = run(netweir.templates.Docs, f"{base}/docs/install", "direct_item", item=Seen)
    assert found == [{"url": f"{base}/docs/install", "heading": "Install"}]
