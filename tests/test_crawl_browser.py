# SPDX-License-Identifier: AGPL-3.0-only
# Copyright 2026 James Conway and the Netweir contributors
"""Crawls that use Chrome: requests that ask for it, and a site that keeps
blocking until a browser passes its challenge. Skipped without Chrome,
unless NETWEIR_REQUIRE_CHROME is set. With NETWEIR_TEST_ENGINE=firefox
they use Firefox instead (browser_engine="firefox"), skipped without it
unless NETWEIR_REQUIRE_FIREFOX is set."""

import asyncio
import json
import os
import threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

import pytest

import netweir

ENGINE = os.environ.get("NETWEIR_TEST_ENGINE", "chrome")
REQUIRED = {"chrome": "NETWEIR_REQUIRE_CHROME", "firefox": "NETWEIR_REQUIRE_FIREFOX"}[ENGINE]
RENDERED = b"""<!DOCTYPE html><ul></ul><script>
for (const name of ['tea', 'cake']) document.querySelector('ul').insertAdjacentHTML('beforeend', `<li>${name}</li>`);
</script>"""

CHALLENGE = b"""<title>Just a moment...</title><script>
setTimeout(() => { document.cookie = 'pass=1; path=/'; location.reload() }, 200)
</script>"""


class Handler(BaseHTTPRequestHandler):
    hits: list[tuple[str, str]] = []

    def log_message(self, *args):
        pass

    def do_GET(self):
        Handler.hits.append((self.path, self.headers.get("User-Agent", "")))
        if self.path.startswith("/guarded") and "pass=1" not in self.headers.get("Cookie", ""):
            self.send_response(403)
            self.send_header("cf-mitigated", "challenge")
            body = CHALLENGE
        else:
            self.send_response(200)
            body = RENDERED
        self.send_header("Content-Type", "text/html")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)


@pytest.fixture(scope="module")
def base():
    if not os.environ.get(REQUIRED):
        try:
            asyncio.run(_probe())
        except netweir.BrowserError as e:
            pytest.skip(str(e))
    server = ThreadingHTTPServer(("127.0.0.1", 0), Handler)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    yield f"http://127.0.0.1:{server.server_port}"
    server.shutdown()
    server.server_close()


async def _probe():
    async with netweir.browser(engine=ENGINE):
        pass


def settings(**kw):
    return netweir.Settings(
        throttle=False,
        start_delay=0,
        obey_robots=False,
        obey_tdmrep=False,
        retries=1,
        backoff_base=0.01,
        backoff_max=0.05,
        **{"browser_engine": ENGINE, **kw},
    )


def test_a_browser_request_reaches_its_callback_rendered_with_the_page_open(base):
    seen = {}

    class Shop(netweir.Spider):
        async def start(self):
            yield netweir.Request(base + "/", browser=True)
            yield netweir.Request(base + "/plain")

        async def parse(self, page):
            seen[page.url] = (
                page.css("li::text").getall(),
                page.browser is not None
                and await page.browser.evaluate("document.querySelectorAll('li').length"),
            )
            self.kept = getattr(self, "kept", []) + [page.browser]

    spider = Shop()
    spider.settings = settings()
    stats = spider.run()
    assert seen[base + "/"] == (["tea", "cake"], 2)
    assert seen[base + "/plain"] == ([], False), "only the request that asked used Chrome"
    assert stats["browser_fetches"] == 1
    assert all(p is None or p.closed for p in spider.kept), "pages close after the callback"


def test_pages_fetched_in_chrome_are_left_out_of_the_warc_and_har_files(base, tmp_path):
    from warcio.archiveiterator import ArchiveIterator

    class Shop(netweir.Spider):
        async def start(self):
            yield netweir.Request(base + "/rendered", browser=True)
            yield netweir.Request(base + "/plain")

        def parse(self, page):
            pass

    spider = Shop()
    spider.settings = settings(warc=str(tmp_path / "c.warc"), har=str(tmp_path / "c.har"))
    assert spider.run()["browser_fetches"] == 1
    with open(tmp_path / "c.warc", "rb") as f:
        uris = [
            r.rec_headers.get_header("WARC-Target-URI")
            for r in ArchiveIterator(f)
            if r.rec_type == "response"
        ]
    assert uris == [base + "/plain"]
    with open(tmp_path / "c.har", encoding="utf-8") as f:
        entries = json.load(f)["log"]["entries"]
    assert [e["request"]["url"] for e in entries] == [base + "/plain"]


def test_on_block_gets_through_in_chrome_and_carries_on_over_http(base):
    names = []

    class Guarded(netweir.Spider):
        async def start(self):
            yield netweir.Request(base + "/guarded/1", callback=self.first)

        def first(self, page):
            names.extend(page.css("li::text").getall())
            yield page.follow("/guarded/2", callback=self.second)

        def second(self, page):
            assert page.browser is None, "fetched over HTTP with the browser's cookie"
            names.extend(page.css("li::text").getall())

    Handler.hits.clear()
    spider = Guarded()
    spider.settings = settings(browser="on_block")
    stats = spider.run()
    # Over HTTP, the cookie goes with the profile of the browser that earned it.
    agent = dict(Handler.hits)["/guarded/2"]
    assert {"chrome": "Chrome/", "firefox": "Firefox/"}[ENGINE] in agent, agent
    # The second page came over HTTP, so its script never ran.
    assert names == ["tea", "cake"]
    assert (stats["browser_fetches"], stats["browser_unblocked"]) == (1, 1)
    assert stats["blocked"] == 2  # the first request's two tries over HTTP


def test_a_block_chrome_got_past_doesnt_pause_the_site(base):
    """The tries a request spent blocked over HTTP were the session Chrome
    replaced: once it gets through, they don't count toward the circuit
    breaker, which would otherwise pause a site that now answers."""
    got = []

    class Guarded(netweir.Spider):
        async def start(self):
            yield netweir.Request(base + "/guarded/0", callback=self.first)

        def first(self, page):
            for n in range(1, 11):
                yield page.follow(f"/guarded/{n}", callback=self.item)

        def item(self, page):
            got.append(page.url)

    spider = Guarded()
    # Four blocks before Chrome, then eleven good answers: 4 in the first
    # 10 responses is past breaker_ratio=0.3 if the four still counted.
    spider.settings = netweir.Settings(
        throttle=False,
        start_delay=0,
        obey_robots=False,
        obey_tdmrep=False,
        retries=3,
        backoff_base=0.01,
        backoff_max=0.05,
        browser="on_block",
        browser_engine=ENGINE,
        breaker_pause=60,
    )
    stats = spider.run()
    assert (stats["blocked"], stats["browser_unblocked"]) == (4, 1)
    assert stats["breaker_trips"] == 0
    assert len(got) == 10


def test_browser_settings_are_checked():
    with pytest.raises(ValueError, match="browser must be"):
        netweir.Settings(browser="sometimes")
    with pytest.raises(ValueError, match="browser_pages"):
        netweir.Settings(browser_pages=0)
    with pytest.raises(ValueError, match='browser_engine must be "chrome", "firefox" or "match"'):
        netweir.Settings(browser_engine="safari")


class Proxy(BaseHTTPRequestHandler):
    """Wants the login user:secret, and answers every request itself."""

    def log_message(self, *args):
        pass

    def do_GET(self):
        if self.headers.get("Proxy-Authorization") != "Basic dXNlcjpzZWNyZXQ=":
            self.send_response(407)
            self.send_header("Proxy-Authenticate", 'Basic realm="test"')
            self.send_header("Content-Length", "0")
            self.end_headers()
            return
        body = f"<p id=via>{self.path}</p>".encode()
        self.send_response(200)
        self.send_header("Content-Type", "text/html")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)


@pytest.mark.parametrize("rotation", [None, "per_request"])
def test_the_crawls_browser_goes_through_its_proxy(base, rotation):
    server = ThreadingHTTPServer(("127.0.0.1", 0), Proxy)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    proxy = f"http://user:secret@127.0.0.1:{server.server_port}"
    seen = []

    class Shop(netweir.Spider):
        async def start(self):
            # Not a loopback address, which the browser would fetch directly.
            yield netweir.Request("http://shop.test/item", browser=True)

        async def parse(self, page):
            seen.append(page.css("#via::text").get())

    spider = Shop()
    # The crawl's proxy, or with rotation the next one of its proxies.
    given = (
        {"proxy": proxy} if rotation is None else {"proxies": (proxy,), "proxy_rotation": rotation}
    )
    spider.settings = settings(**given)
    try:
        assert spider.run()["browser_fetches"] == 1
    finally:
        server.shutdown()
        server.server_close()
    assert seen == ["http://shop.test/item"]


@pytest.mark.skipif(ENGINE != "firefox", reason="Firefox's own: it needs Firefox installed")
def test_match_fetches_in_the_browser_the_profile_is(base):
    agents = []

    class Shop(netweir.Spider):
        async def start(self):
            yield netweir.Request(base + "/", browser=True)

        async def parse(self, page):
            agents.append(await page.browser.evaluate("navigator.userAgent"))

    spider = Shop()
    spider.settings = settings(profile="firefox", browser_engine="match")
    assert spider.run()["browser_fetches"] == 1
    assert len(agents) == 1 and "Firefox/" in agents[0], agents


def test_a_resumed_crawl_still_fetches_browser_requests_in_chrome(base, tmp_path):
    class Stop(Exception):
        pass

    runs = []

    class Once(netweir.Spider):
        async def start(self):
            yield netweir.Request(base + "/again", browser=True)

        def parse(self, page):
            runs.append(page.browser is not None)
            if len(runs) == 1:
                raise Stop

    spider = Once()
    spider.settings = settings(checkpoint=str(tmp_path / "state"), fail_fast=True)
    with pytest.raises(Stop):
        spider.run()
    spider = Once()
    spider.settings = settings(checkpoint=str(tmp_path / "state"))
    spider.run()
    assert runs == [True, True]


def test_the_javascript_tutorials_browser_spider_reads_every_quote(base, tmp_path):
    """docs/tutorial-javascript.md's quotes_browser.py, run against the local
    copy of quotes.toscrape.com/js (tests/docs_quotes.py), where a script
    draws the quotes: Chrome runs it, and the selectors find all 100."""
    from docs_quotes import QUOTES, Quotes
    from local_server import serve
    from test_docs_tutorial_javascript import REAL, files

    from netweir import _cli

    servers = serve(Quotes)
    site = f"http://127.0.0.1:{servers[0].server_address[1]}/"
    try:
        code = files()["quotes_browser.py"].replace(REAL, site)
        (tmp_path / "quotes.py").write_text(code, encoding="utf-8")
        out = tmp_path / "quotes.jsonl"
        args = ["crawl", str(tmp_path / "quotes.py"), "-o", str(out)]
        assert _cli.main([*args, "-s", f"browser_engine={ENGINE}"]) == 0
    finally:
        for s in servers:
            s.shutdown()
            s.server_close()
    items = [json.loads(line) for line in out.read_text(encoding="utf-8").splitlines()]
    assert len(items) == QUOTES
    assert {i["text"] for i in items} == {f"Quote {n}." for n in range(1, QUOTES + 1)}


def test_the_blocks_tutorials_spider_gets_through_with_one_browser_page(base, tmp_path):
    """docs/tutorial-blocks.md: with browser="on_block", Chrome passes
    guarded.py's challenge once, and the ten items come over HTTP."""
    from test_docs_tutorial_blocks import DOC, crawl, guarded_site

    site, servers = guarded_site(tmp_path)
    try:
        items, stats = crawl(
            tmp_path, site, "-s", "browser=on_block", "-s", f"browser_engine={ENGINE}"
        )
    finally:
        for s in servers:
            s.shutdown()
            s.server_close()
    assert sorted(i["name"] for i in items) == sorted(f"Item {n}" for n in range(1, 11))
    assert (stats["browser_fetches"], stats["browser_unblocked"]) == (1, 1)
    assert stats["breaker_trips"] == 0
    text = DOC.read_text(encoding="utf-8")
    assert "browser_fetches 1, browser_unblocked 1" in text and "items 10" in text


def test_the_playwright_guides_netweir_script_reads_every_quote(base, tmp_path, capsys):
    """docs/migrate-playwright.md's quotes_netweir.py, against the local copy
    of quotes.toscrape.com/js: it walks the ten pages in the browser."""
    from docs_quotes import QUOTES, Quotes
    from local_server import serve
    from test_docs_migrate_playwright import run

    servers = serve(Quotes)
    site = f"http://127.0.0.1:{servers[0].server_address[1]}/"
    try:
        swap = [("netweir.browser()", f"netweir.browser(engine={ENGINE!r})")]
        out = run(tmp_path, "quotes_netweir.py", site, capsys, swap)
    finally:
        for s in servers:
            s.shutdown()
            s.server_close()
    assert out == f"{QUOTES} quotes\n"
