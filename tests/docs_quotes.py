# SPDX-License-Identifier: AGPL-3.0-only
# Copyright 2026 James Conway and the Netweir contributors
"""A local copy of quotes.toscrape.com, for the tutorials' tests: 10 pages
of 10 quotes (/ and /page/N/), a login form at /login with a CSRF token
tied to a session cookie, and a Goodreads link on each quote that only a
logged-in visitor sees, as on the real site. /js/ and /js/page/N/ are the
same quotes drawn by a script from a `var data = [...]` in the page, as
the real site's JavaScript pages are."""

import json
import secrets
from http.cookies import SimpleCookie
from http.server import BaseHTTPRequestHandler
from urllib.parse import parse_qs

PAGES = 10
PER_PAGE = 10
QUOTES = PAGES * PER_PAGE

_tokens: dict[str, str] = {}  # session id -> CSRF token
_logged_in: set[str] = set()


def _quote(n: int, logged_in: bool) -> str:
    goodreads = (
        f' - <a href="http://goodreads.com/author/show/{n}.Author_{n}">(Goodreads page)</a>'
        if logged_in
        else ""
    )
    return (
        f'<div class="quote"><span class="text">Quote {n}.</span>'
        f'<span>by <small class="author">Author {n}</small> '
        f'<a href="/author/Author-{n}">(about)</a>{goodreads}</span></div>'
    )


def _page(page: int, logged_in: bool) -> str:
    first = (page - 1) * PER_PAGE + 1
    quotes = "".join(_quote(n, logged_in) for n in range(first, first + PER_PAGE))
    nxt = f'<li class="next"><a href="/page/{page + 1}/">Next</a></li>' if page < PAGES else ""
    who = '<a href="/logout">Logout</a>' if logged_in else '<a href="/login">Login</a>'
    return (
        f'<!doctype html><html><body><p>{who}</p>{quotes}<ul class="pager">{nxt}</ul></body></html>'
    )


def _js_page(page: int) -> str:
    first = (page - 1) * PER_PAGE + 1
    data = [
        {"text": f"Quote {n}.", "author": {"name": f"Author {n}"}, "tags": ["t"]}
        for n in range(first, first + PER_PAGE)
    ]
    nxt = f'<li class="next"><a href="/js/page/{page + 1}/">Next</a></li>' if page < PAGES else ""
    draw = (
        "for (var i in data) { var d = data[i]; document.write(\"<div class='quote'>"
        "<span class='text'>\" + d['text'] + \"</span><span>by <small class='author'>\""
        " + d['author']['name'] + '</small></span></div>'); }"
    )
    return (
        "<!doctype html><html><body><script>\n"
        f"    var data = {json.dumps(data, indent=4)};\n    {draw}\n</script>"
        f'<nav><ul class="pager">{nxt}</ul></nav></body></html>'
    )


class Quotes(BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def _session(self) -> str | None:
        jar = SimpleCookie(self.headers.get("Cookie", ""))
        return jar["session"].value if "session" in jar else None

    def _send(self, status: int, body: str = "", headers: dict | None = None):
        data = body.encode()
        self.send_response(status)
        for k, v in (headers or {}).items():
            self.send_header(k, v)
        self.send_header("Content-Type", "text/html; charset=utf-8")
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)

    def do_GET(self):
        path = self.path.split("?", 1)[0]
        sid = self._session()
        if path == "/login":
            headers = {}
            if sid is None:
                sid = secrets.token_hex(8)
                headers["Set-Cookie"] = f"session={sid}; Path=/"
            token = _tokens.setdefault(sid, secrets.token_hex(16))
            form = (
                '<form action="/login" method="post">'
                f'<input type="hidden" name="csrf_token" value="{token}"/>'
                '<input type="text" name="username"/><input type="password" name="password"/>'
                '<input type="submit" value="Login"/></form>'
            )
            return self._send(200, f"<!doctype html><html><body>{form}</body></html>", headers)
        if path == "/js/" or (path.startswith("/js/page/") and path.endswith("/")):
            n = path.removeprefix("/js/").removeprefix("page/").removesuffix("/") or "1"
            if n.isdigit() and 1 <= int(n) <= PAGES:
                return self._send(200, _js_page(int(n)))
            return self._send(404)
        page = 1 if path == "/" else None
        if path.startswith("/page/") and path.endswith("/"):
            n = path.removeprefix("/page/").removesuffix("/")
            page = int(n) if n.isdigit() and 1 <= int(n) <= PAGES else None
        if page is None:
            return self._send(404)
        self._send(200, _page(page, sid in _logged_in))

    def do_POST(self):
        sid = self._session()
        length = int(self.headers.get("Content-Length", 0))
        form = parse_qs(self.rfile.read(length).decode())
        token = form.get("csrf_token", [""])[0]
        if self.path != "/login" or sid is None or _tokens.get(sid) != token:
            return self._send(403, "<p>Bad CSRF token</p>")
        if form.get("username", [""])[0]:
            _logged_in.add(sid)
        self._send(302, headers={"Location": "/"})
