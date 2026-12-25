# SPDX-License-Identifier: AGPL-3.0-only
# Copyright 2026 James Conway and the Netweir contributors
"""A local bookshop for the tutorials' tests, shaped like
books.toscrape.com, which the tutorials use: 50 listing pages of 20 books
(the first at /, the rest at /catalogue/page-N.html), each linking a book's
page at /catalogue/<slug>_<n>/index.html with its title, price, UPC and
stock. A tutorial's code runs against it with the real site's address
swapped for this one."""

import random
from http.server import BaseHTTPRequestHandler

BOOKS = 1000
PER_PAGE = 20
PAGES = BOOKS // PER_PAGE

_rng = random.Random(7)
_WORDS = [
    "light",
    "attic",
    "tipping",
    "velvet",
    "soumission",
    "sharp",
    "objects",
    "sapiens",
    "requiem",
    "dark",
    "secret",
    "river",
]


def book(n: int) -> dict:
    """The n-th book (1-based): the same every run."""
    r = random.Random(n)
    title = " ".join(r.choice(_WORDS) for _ in range(r.randint(2, 4))).title()
    return {
        "n": n,
        "title": f"{title} {n}",
        "slug": f"book-{n}",
        "price": f"{r.randint(1000, 5999) / 100:.2f}",
        "upc": f"{r.getrandbits(64):016x}",
        "stock": r.randint(1, 22),
    }


def _listing(page: int) -> str:
    first = (page - 1) * PER_PAGE + 1
    items = []
    for n in range(first, first + PER_PAGE):
        b = book(n)
        href = (
            f"{b['slug']}_{n}/index.html" if page > 1 else f"catalogue/{b['slug']}_{n}/index.html"
        )
        items.append(
            f'<li><article class="product_pod"><h3><a href="{href}" title="{b["title"]}">{b["title"][:20]}</a></h3>'
            f'<p class="price_color">£{b["price"]}</p></article></li>'
        )
    nxt = ""
    if page < PAGES:
        nxt_href = f"page-{page + 1}.html" if page > 1 else "catalogue/page-2.html"
        nxt = f'<li class="next"><a href="{nxt_href}">next</a></li>'
    return (
        "<!doctype html><html><head><title>All products | Books</title></head><body>"
        f'<h1>All products</h1><ol class="row">{"".join(items)}</ol><ul class="pager">{nxt}</ul></body></html>'
    )


def _book_page(n: int) -> str:
    b = book(n)
    return (
        f"<!doctype html><html><head><title>{b['title']} | Books</title></head><body>"
        f'<div class="product_main"><h1>{b["title"]}</h1><p class="price_color">£{b["price"]}</p>'
        f'<p class="instock availability">In stock ({b["stock"]} available)</p></div>'
        f'<table class="table"><tr><th>UPC</th><td>{b["upc"]}</td></tr></table></body></html>'
    )


class Shop(BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def do_GET(self):
        path = self.path.split("?", 1)[0]
        body = None
        if path in ("/", "/index.html"):
            body = _listing(1)
        elif path.startswith("/catalogue/page-") and path.endswith(".html"):
            n = int(path.removeprefix("/catalogue/page-").removesuffix(".html"))
            body = _listing(n) if 1 < n <= PAGES else None
        elif path.startswith("/catalogue/") and path.endswith("/index.html"):
            n = int(path.removesuffix("/index.html").rsplit("_", 1)[1])
            body = _book_page(n) if 1 <= n <= BOOKS else None
        if body is None:
            self.send_response(404)
            self.end_headers()
            return
        data = body.encode()
        self.send_response(200)
        self.send_header("Content-Type", "text/html; charset=utf-8")
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)
