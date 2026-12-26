# Moving from Scrapling

Scrapling and Netweir want the same things from a scraper: pages fetched
as a real browser would fetch them, selectors that survive a redesign,
and a browser for when nothing else gets through. So most of a Scrapling
spider carries over as it is. The selectors don't change at all. This
page ports one spider, then maps the rest.

## One spider, both ways

A Scrapling spider for a bookshop:

```python
# scrapling_books.py
from scrapling.spiders import Request, Spider


class Books(Spider):
    name = "books"
    start_urls = ["https://books.toscrape.com/"]
    concurrent_requests = 32

    async def parse(self, response):
        for book in response.css("article.product_pod"):
            yield {
                "title": book.css("h3 a::attr(title)").get(),
                "price": book.css(".price_color::text").get(),
            }
        next_page = response.css("li.next a::attr(href)").get()
        if next_page:
            yield Request(response.urljoin(next_page), callback=self.parse)


if __name__ == "__main__":
    Books().start().items.to_jsonl("books.jsonl")
```

And in Netweir:

```python
# netweir_books.py
import netweir


class Books(netweir.Spider):
    start_urls = ["https://books.toscrape.com/"]
    settings = netweir.Settings(concurrency=32)

    async def parse(self, page):
        for book in page.css("article.product_pod"):
            yield {
                "title": book.css("h3 a::attr(title)").get(),
                "price": book.css(".price_color::text").get(),
            }
        next_page = page.css("li.next a::attr(href)").get()
        if next_page:
            yield page.follow(next_page)
```

```shell
python scrapling_books.py
netweir crawl netweir_books.py -o books.jsonl
```

Both write the same 1,000 books. What changed: the import, settings in
one `netweir.Settings` instead of class attributes, `page.follow()` for
building the next request, no `name`, and no `__main__` block, since
`netweir crawl` runs the file and writes the output. The parse method and
its selectors are the same code.

One difference you'll notice: Netweir reads robots.txt and paces itself
by default (`obey_robots` and `throttle` in [Settings](settings.md)),
where a Scrapling spider does neither unless you turn them on.

## Fetching one page

```python
from scrapling.fetchers import Fetcher

page = Fetcher.get("https://books.toscrape.com/", impersonate="chrome")
```

becomes

```python
import netweir

page = netweir.get("https://books.toscrape.com/")
```

Netweir looks like Chrome by default: its TLS handshake, HTTP/2 settings
and headers, recorded from the real browser. `profile="firefox"` or
`"safari"` changes which. For many requests that share cookies, a
`netweir.Client` does what a `FetcherSession` does.

## Selectors that survive a redesign

Scrapling saves an element with `auto_save=True` and finds it again
after a redesign with `adaptive=True`:

```python
price = page.css(".price_color", auto_save=True)   # while it works
price = page.css(".price_color", adaptive=True)    # after the site changed
```

In Netweir it's one argument, used the same way before and after:

```python
price = page.css(".price_color::text", track="price")
price.relocated   # True when the selector missed and it was found by similarity
```

Each time the selector matches, Netweir remembers what the element looked
like, per site, under the name you gave it. When it stops matching, it
scores the page's elements against that memory and uses the best one if
it's close enough, with a warning. It won't guess when several elements
look the same, or when a label beside the element has changed:
[Self-healing: tracked selectors](self-healing.md#tracked-selectors)
has the rules.

## When you need a browser

Scrapling's `StealthyFetcher` loads the page in a browser. Netweir's
equivalent is `netweir.browser()`, a Chrome tuned not to look automated
(or Firefox, with `engine="firefox"`): see [Browser](browser.md).

In a spider you rarely need it for every page. `netweir.Request(url,
browser=True)` sends one request through Chrome, and `browser="on_block"`
sends a page there only when the HTTP client was blocked, then hands the
cookies Chrome earned back to the HTTP client for the rest of the crawl.
[Tutorial: scrape a page that needs JavaScript](tutorial-javascript.md)
shows when to reach for it.

## What maps to what

| Scrapling | Netweir |
|---|---|
| `Fetcher.get(url)`, `AsyncFetcher` | `netweir.get(url)`, `await netweir.Client().get(url)` |
| `FetcherSession` | `netweir.Client` |
| `impersonate="chrome"` | the default; `profile="firefox"` or `"safari"` |
| `StealthyFetcher`, `StealthySession` | `netweir.browser()`, or `browser=True` / `"on_block"` in a crawl |
| `response.css(...)`, `.xpath(...)`, `::text`, `.get()`, `.getall()` | the same |
| `response.find_all(...)`, `.find(...)` | `page.find_all(...)`, `.find(...)`, with Beautiful Soup's arguments: see [Selecting](selecting.md) |
| `auto_save=True`, `adaptive=True` | `track="name"` |
| `Spider`, `start_urls`, `async def parse` | `netweir.Spider`, the same |
| `Request(url, callback=...)` | `page.follow(href, callback=...)` or `netweir.Request(url, callback=...)` |
| `concurrent_requests` | `Settings(concurrency=...)` |
| `concurrent_requests_per_domain` | `Settings(per_domain=...)` |
| `robots_txt_obey` (off by default) | `obey_robots` (on by default) |
| `autothrottle_enabled` (off by default) | `throttle` (on by default) |
| `Spider(crawldir=...)`, pause and resume | `Settings(checkpoint=...)`: see [Tutorial: crawl with a checkpoint](tutorial-checkpoints.md) |
| `development_mode` | `Settings(cache=...)`, which replays responses from disk |
| `result.items.to_jsonl(path)` | `netweir crawl spider.py -o items.jsonl` |

The rest of a crawl (retries, blocks, proxies, output files and serving
spiders as jobs) is in [Crawling](crawling.md) and
[Self-healing](self-healing.md).
