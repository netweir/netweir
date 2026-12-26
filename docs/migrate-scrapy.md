# Moving from Scrapy

Most Scrapy spiders move to Netweir by changing their imports and a few
names. Your selectors, pipelines, middlewares, item loaders and project
commands come with you. This page ports one spider, then lists what maps to
what; [Crawling: coming from Scrapy](crawling.md#coming-from-scrapy) has
every difference in detail.

## One spider, both ways

Here's a Scrapy spider for a bookshop:

```python
# scrapy_books.py
import scrapy


class Books(scrapy.Spider):
    name = "books"
    start_urls = ["https://books.toscrape.com/"]
    custom_settings = {"CONCURRENT_REQUESTS": 32}

    def parse(self, response):
        for book in response.css("article.product_pod"):
            yield {
                "title": book.css("h3 a::attr(title)").get(),
                "price": book.css(".price_color::text").get(),
            }
        next_page = response.css("li.next a::attr(href)").get()
        if next_page:
            yield response.follow(next_page, self.parse)
```

And the same spider in Netweir:

```python
# netweir_books.py
import netweir


class Books(netweir.Spider):
    start_urls = ["https://books.toscrape.com/"]
    settings = netweir.Settings(concurrency=32)

    def parse(self, page):
        for book in page.css("article.product_pod"):
            yield {
                "title": book.css("h3 a::attr(title)").get(),
                "price": book.css(".price_color::text").get(),
            }
        next_page = page.css("li.next a::attr(href)").get()
        if next_page:
            yield page.follow(next_page)
```

What changed: the import, `response` for `page` (the name is yours; the
object answers the same selectors), settings as attributes instead of
upper-case names, and no `name`, since `netweir crawl` takes the file. The
selectors didn't change at all: `::text`, `::attr()`, `.get()` and
`.getall()` are parsel's. Run it the same way:

```shell
scrapy runspider scrapy_books.py -o books.jsonl
netweir crawl netweir_books.py -o books.jsonl
```

Both write the same 1,000 books. One difference you'll notice: Netweir reads
robots.txt and paces itself by default, where Scrapy's `runspider` doesn't.

## What maps to what

| In Scrapy | In Netweir |
|---|---|
| `scrapy crawl` / `scrapy runspider` | `netweir crawl` (a project's spider name, or a file) |
| `scrapy shell`, `fetch`, `view`, `parse`, `check` | `netweir shell`, `fetch`, `view`, `parse`, `check` |
| `scrapy startproject`, `genspider`, `list` | `netweir startproject`, `genspider`, `list` |
| `scrapy.Spider`, `CrawlSpider` with `Rule` | `netweir.Spider`, with `rules = [netweir.Follow(...)]` |
| `response` | `page`: the same `css()`, `xpath()`, `urljoin()`, `follow()`, `follow_all()` |
| `scrapy.Request(url, callback=...)` | `netweir.Request(url, callback=...)`, or `page.follow(url, callback=...)` |
| `custom_settings`, `settings.py` | `settings = netweir.Settings(...)` |
| `ITEM_PIPELINES = {"path.Pipeline": 300}` | `pipelines = [Pipeline]`, in that order |
| `DOWNLOADER_MIDDLEWARES` | `middlewares = [...]`, the same methods |
| `scrapy.loader.ItemLoader` | `netweir.loader.ItemLoader` |
| `FilesPipeline`, `ImagesPipeline` | `netweir.files(...)`, `netweir.images(...)` |
| `DOWNLOAD_TIMEOUT`, `RETRY_TIMES`, `REDIRECT_MAX_TIMES` | `timeout`, `retries`, `max_redirects` |
| `JOBDIR` | `checkpoint`, which also survives a crash or `kill -9` |
| scrapyd | `netweir serve` |
| `json.loads(response.text)` and a walk | `page.jmespath("items[].name")` |

## Or keep Scrapy

If you'd rather not move the spider at all, Netweir can be Scrapy's download
handler: Scrapy keeps scheduling and your project stays as it is, and the
requests go out through Netweir's browser-identical TLS and HTTP/2. See
[Crawling: or keep Scrapy, and fetch with Netweir](crawling.md#or-keep-scrapy-and-fetch-with-netweir).

## What doesn't come with you

- Settings as dotted paths and numbers: pipelines and middlewares are
  classes or objects in a list.
- The telnet console: read the stats from the
  [metrics endpoint](monitoring.md#from-outside-a-metrics-endpoint-for-prometheus) instead.
- Twisted: an errback gets `(request, error)`, not a Twisted failure.
- `HTTPAUTH_DOMAIN=None`, which sends a login to every site: `http_auth`
  needs a domain.

The full list is in [Crawling: coming from Scrapy](crawling.md#coming-from-scrapy).
