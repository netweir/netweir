# Crawling

A spider is a class. Netweir's engine, in Rust, runs the queue, robots.txt,
throttling and deduplication; your code says what to take from each page
and which links to follow.

This page covers spiders, requests, sitemaps, running a crawl and its
manners. The rest of crawling has pages of its own:

- [Recrawling and archiving](recrawling.md): a cache while you develop,
  skipping what earlier runs got, and WARC and HAR archives.
- [Items: pipelines, files and exporters](pipelines.md): what happens to
  an item after your callback yields it.
- [Middlewares, signals and workers](extending.md): changing how a crawl
  runs, and parsing in worker processes.
- [Checking and watching a crawl](monitoring.md): validating items,
  checks at the end, and stats while it runs.

## Spiders

```python
import netweir


class Quotes(netweir.Spider):
    start_urls = ["https://quotes.toscrape.com/"]
    settings = netweir.Settings(concurrency=32)

    async def parse(self, page):
        for quote in page.css("div.quote"):
            yield {
                "text": quote.css(".text::text").get(),
                "author": quote.css(".author::text").get(),
            }
        for request in page.follow_all(page.css("li.next a::attr(href)")):
            yield request
```

A callback receives a `Page` and yields (or returns) items and requests:

- An **item** is a dict or a dataclass instance.
- A **request** is `page.follow(href)`, which resolves `href` against the
  page (and its `<base href>`), or a `netweir.Request`.

The engine builds an HTML page's tree (`text/html` or XHTML, with a 2xx
status, of 64 KiB or more) before its callback runs, on its own threads,
so `page.css()` finds it ready and Python carries on with other pages
meanwhile. Other pages, XML among them, are parsed when the callback
first reads them: a small page parses faster than it would change
threads. With `workers`, each worker parses its own pages instead.

Pages reach callbacks as they're ready, not in the order they were
requested. A page of 1 MiB or more doesn't hold up the pages fetched
alongside it: it goes to its callback once it's parsed. At most half the
cores parse those at once, and at most 64 MiB of them are parsed or
waiting at a time, since a tree takes about seven times its page; a
bigger page waits its turn and goes alone.

A callback can be an async generator, a generator, a coroutine or a plain
function. Override `start()` instead of setting `start_urls` when the first
requests need more than a URL; it can be an async generator, a generator or
return a list. A spider from before Scrapy 2.13 overrides `start_requests()`
instead, and that works as it is: the default `start()` yields what
`start_requests()` gives, and the default `start_requests()` gives
`start_urls` and `sitemap_urls`, so `yield from super().start_requests()`
adds to them.

`allowed_domains` keeps a crawl on the sites you mean it to visit:

```python
class Shop(netweir.Spider):
    start_urls = ["https://example.com/"]
    allowed_domains = ["example.com"]  # and www.example.com, shop.example.com...
```

A request to any other site is dropped, counted as `offsite` in the stats,
and logged once per site. A domain covers its subdomains, and one with a
port (`"example.com:8443"`) allows only that port. A request with
`dont_filter=True` goes anywhere. Put domains in the list, not URLs; a URL
is an error.

## Requests

```python
netweir.Request(
    "https://example.com/item/1",
    callback="item",            # a method name, or a function
    errback="lost",             # called with (request, error) if no response arrives
    meta={"category": "tools"}, # comes back as page.meta
    cb_kwargs={"shelf": "new"}, # called as item(page, shelf="new"); page.cb_kwargs too
    priority=5,                 # higher first, among one site's requests
    headers={"Accept-Language": "de-DE"},
    dont_filter=False,          # True fetches it even if seen before
    browser=False,              # True fetches it in Chrome
    steps=[steps.click("#more")],    # done in Chrome before the callback (netweir.steps)
    method="GET",               # or POST, PUT...; with one of form=, json=, body=
    referer="https://example.com/",  # the page it comes from; page.follow sets it
    proxy="http://10.0.0.9:8080",    # this one request goes through this proxy
    timeout=10,                 # seconds, in place of the crawl's timeout
    max_redirects=3,            # in place of the crawl's max_redirects
    allow_redirects=False,      # the callback gets the redirect itself
    auth=("ada", "secret"),     # HTTP Basic, to this request's own site
    cookies={"currency": "EUR"},     # into its jar, and sent; meta["cookiejar"] names the jar
)
```

With `allow_redirects=False` the callback gets the 3xx as its page:
`page.status` is 301 or 302, and `page.headers["location"]` says where it
pointed. `auth` goes to the request's own origin (scheme, host and port)
and is dropped if a redirect leaves it, as a browser drops it; for a login
to a whole domain, use the `http_auth` [setting](settings.md#fetching).
A login written into the URL (`https://ada:secret@intranet/`) becomes
`auth`. Scrapy's meta keys work too, when the field isn't set:
`download_timeout`, `dont_redirect`, `redirect_ttl` and `http_user`,
`http_pass` and `http_auth_domain`.

A [checkpoint](self-healing.md#checkpoints) and a [shared queue](distributed.md)
keep a request's user and domain, never its password, so a crawl that
resumes or leases that request needs the password again: put it in the
`saved_logins` [setting](settings.md#fetching), read from wherever you keep
secrets. Without it the request goes without its login, and the crawl warns
you once.

The highest priority a page gets is one below the largest 32-bit
integer, which is kept for file downloads, so priorities from there up
tie and go in the order they were submitted.

`page.depth` is how many links the crawl followed from a start page to get
here. A request the same as one already seen (same method, URL and body,
ignoring fragments, query order and tracking parameters such as `utm_*`) is
dropped unless `dont_filter=True`. So is a request that redirects to a page
the crawl already has, such as a link without its trailing slash to a
product fetched with one: it's counted in `duplicates` and logged as
skipped. A redirect back to a URL the same request already passed through,
as a login wall does after setting a cookie, is followed. Forms, JSON and other bodies are in
[Forms, logins and APIs](forms.md); cookies, several logged-in users in one
crawl and starting a crawl logged in are in [Sessions and cookies](sessions.md).

A request with `browser=True` is loaded in Chrome, so the callback sees the
page after its JavaScript ran, and `page.browser` is the live page for
clicking and typing until the callback returns. See
[Browser](browser.md#in-a-crawl). For the clicking and typing every page
needs (a cookie banner, "Load more", a search box), give the request
`steps` instead, and Chrome does them before the callback sees the page.
See [Steps](steps.md).

## Sitemaps

Most sites list their pages in sitemaps, which is often the quickest way to
reach every product or article. Point `sitemap_urls` at a sitemap, a
sitemap index, or the site's robots.txt (whose `Sitemap:` lines name them),
and say which callback each kind of page goes to:

```python
class Shop(netweir.Spider):
    sitemap_urls = ["https://example.com/robots.txt"]
    sitemap_rules = [
        ("/product/", "product"),  # the first regex a URL matches wins
        ("/blog/", "post"),
    ]
    sitemap_follow = ["/sitemap-products"]  # which sitemaps of an index to read

    def product(self, page):
        yield {"name": page.css("h1::text").get()}

    def post(self, page):
        ...
```

Pages no rule matches are skipped; with the default rules every page goes
to `parse`. `sitemap_follow` defaults to every sitemap an index lists.
Sitemaps can be XML (`urlset` or `sitemapindex`), gzipped (`.xml.gz`), or
plain text with one URL per line. `sitemap_alternate_links = True` also
crawls the other-language versions a sitemap gives for a page
(`xhtml:link rel="alternate"`).

To choose entries by what the sitemap says about them, override
`sitemap_filter`. Each entry is a dict with `loc`, `lastmod`,
`changefreq`, `priority` (None where the sitemap doesn't say) and
`alternates`:

```python
class Recent(netweir.Spider):
    sitemap_urls = ["https://example.com/sitemap.xml"]

    def sitemap_filter(self, entries):
        for entry in entries:
            if (entry["lastmod"] or "") >= "2026-10-01":
                yield entry
```

Sitemaps are read in one pass, without building a tree, so one of
hundreds of thousands of URLs costs little more memory than its entries.
They're read in recover mode (see
[Broken and hostile XML](xml.md#broken-and-hostile-xml)), since so many
are a little broken: an undeclared `image:` or `xhtml:` prefix, an
`&nbsp;`, a stray `&`, a control character, a PHP warning after the end
or an attribute given twice is repaired, with one warning for the
sitemap saying what was. One that can't be read is logged and skipped.
Sitemaps are read no further than `max_response_size`, after unzipping,
for no more than 10 seconds each, and with the same limits as any XML:
nothing is fetched, and entities a sitemap declares are expanded only so
far, so a hostile one can't fill memory. Element names are matched
without regard to case or namespace, as sitemaps in the wild vary in
both.

`sitemap_urls` and `start_urls` can be used together.

## Running

```python
stats = Quotes().run(output="quotes.jsonl")
```

`run()` crawls to the end and returns the stats: pages fetched and failed,
items, duplicates, pages robots.txt kept out, retries, blocks and more.
`await spider.crawl(output=...)` does the same inside an event loop you
already have.

From the shell:

```
netweir crawl quotes.py -o quotes.jsonl -s concurrency=16 -s max_depth=3
```

Inside a [project](project.md), give a spider's name instead of a file:
`netweir crawl quotes -o quotes.jsonl`. `netweir runspider` is another name
for `netweir crawl`, as in Scrapy.

`-s` sets any [setting](settings.md); `--spider NAME` picks one when the file
defines several; `--queue redis://host:6379/0` shares the crawl with
processes on other machines ([One crawl, many machines](distributed.md));
`-q` shows only warnings and errors. A mistake on the
command line (an unknown setting, a bad value, a path that can't be
written) exits with status 2 and one line saying why.

`-a NAME=VALUE` sets an attribute of the spider, as a string, the way
Scrapy's spider arguments do: with `-a category=fiction`, `self.category`
is `"fiction"`, in worker processes too. `--stats stats.json` writes the
crawl's stats to a file when it ends, however it ends, with
`finish_reason` among them, and keeps it up to date while the crawl runs
([Watching a crawl as it runs](monitoring.md#watching-a-crawl-as-it-runs)).

Ctrl-C stops a crawl cleanly: the items so far are closed off in the
output file, a checkpoint records where it got to, and the command exits
with status 130. SIGTERM, which `kill` and service managers send, does the
same, and so does Ctrl-Break on Windows. After a run in Python,
`spider.stats` holds the stats too, including those of a run that was
interrupted or raised.

To run spiders as jobs that you schedule, watch and cancel over HTTP, as
scrapyd does for Scrapy, see [Running spiders as a service](serve.md).

### Stopping early

A crawl that should end before it runs out of pages takes a limit:

```
netweir crawl quotes.py -o quotes.jsonl -s max_items=500 -s max_time=600
```

`max_items` stops it once that many items are written, exactly that many.
`max_pages` sends that many requests, a retry counting as one, and stops
once their pages have been through the callbacks. `max_errors` stops it
once callbacks and pipelines have raised that many exceptions,
`max_time` after that many seconds, and `max_memory` once the crawl has
used that many MiB of memory; requests still in flight when one of those
four stops it are dropped, not waited for.

`max_memory` counts the most memory the crawl has held at once, its
peak, as the operating system reports it, and adds each worker process's
peak when there are `workers`. It's read about once a second, waiting
pages included, so a crawl can pass the limit by what it takes in that
second before it stops. A worker reports its peak each time a callback
returns, so with `workers` one callback's memory can go over too. Leave
room. `memory_warning` logs a warning, once, at a lower mark, to
see a crawl's growth before it's stopped:

```
netweir crawl books.py -o books.jsonl -s memory_warning=1500 -s max_memory=2000
```

After a run, `spider.finish_reason` says why it ended: `"finished"` when
there was nothing left to fetch, or the name of the limit.

With a [checkpoint](self-healing.md#checkpoints), running a stopped crawl again carries on
from where it stopped, and the limits count afresh: `max_items=500` gives
the next 500.

## Being polite

By default Netweir reads each site's robots.txt (RFC 9309) and stays out of
what it disallows, skips pages whose owners reserve text and data mining
rights (TDMRep), and adapts its pace to each site: the delay between
requests moves toward the site's response time, and a 429 or a block slows
it further. Turning robots.txt off (`obey_robots=False`) logs a warning
once per crawl.

The delay is the one the site sees. A request that has to wait for a new
connection (DNS, a TLS handshake, a proxy's tunnel) leaves when that
connection is made, and the next request to the site goes a delay after
that, not a delay after the first was handed out. Scrapy counts from the
handing out, so behind a 400 ms handshake the next request, on a quicker
connection, can reach the site well inside a 300 ms `DOWNLOAD_DELAY`;
Netweir holds it back until the first has gone. A
page rendered in Chrome is the exception: Chrome makes its own
connections, and its delay still counts from when it was handed to Chrome.

That costs some speed at the start, and whenever a site's connections
close. While a new connection is being made nothing else goes to that
site, so a crawl that needs several (up to `per_domain` of them) opens
them one at a time, each a delay plus a handshake after the last: with
a 300 ms delay and a 100 ms handshake, four requests that each need a
connection of their own reach the site 1.3 s after the first was handed
out, where Scrapy's take 1.0 s. A site with no
delay isn't held back at all. A connection gets as long as the request
`timeout` to be made, and never less than the 30 seconds Chrome gives a
TLS handshake; one that never answers is given up then, even when no
request is waiting on it any more.

## Coming from Scrapy

`startproject`, `genspider`, `list`, `parse`, `check` and `version` are
there, contracts included; see [Projects](project.md).

Pipelines, middlewares, spider middlewares and signal handlers written
for Scrapy carry over: `process_item`, `open_spider`, `close_spider`,
`DropItem`, every downloader and spider middleware method, `IgnoreRequest`,
`CloseSpider`, `DontCloseSpider`, `NotConfigured`, `from_crawler`,
`spider.logger` and `request.replace()` all work. The differences:

- They're listed as classes or objects (`pipelines = [Database]`), not as
  dotted paths in settings, in the order of their numbers there. There's
  no `spider.settings.get()`; settings are attributes, as
  `spider.settings.concurrency`, and `crawler.settings.get()` reads only
  the spider's `custom_settings`.
- `process_request` runs when your code makes the request, before the
  duplicate filter, rather than just before the fetch: the engine keeps
  the queue in Rust. An exception other than `IgnoreRequest` there is
  counted as an error, not passed to `process_exception`.
- `response` in a handler or middleware is a Netweir `Page`, and an
  errback gets `(request, error)` rather than a Twisted failure; signal
  handlers get a `failure` with `value`, as Scrapy's do.
- `request_reached_downloader`, `headers_received` and `bytes_received`
  aren't sent (see [Signals](extending.md#signals)), and `request_dropped` is sent
  for every request that went nowhere (a middleware's drop, offsite, too
  deep), not only for a duplicate.
- `CloseSpider` from a pipeline ends the crawl; Scrapy only sends
  `item_error`.
- `crawler.stats` and `spider.stats` are the same collector, live
  while the crawl runs. A key that's one of Netweir's own stats
  (`fetched`, `items` and the rest) raises ValueError when you set it, so
  name yours differently. LogStats is the progress line
  (`stats_interval` for `LOGSTATS_INTERVAL`), and
  [`metrics_port`](monitoring.md#from-outside-a-metrics-endpoint-for-prometheus) does
  what scrapy-prometheus-exporter does, with nothing to install.
- There's no telnet console. It gives anyone who connects a Python prompt
  inside the crawl, behind a password sent in clear text, and it's mostly
  used to read the stats or pause the engine. Read the stats from the
  metrics endpoint instead. To pause, stop the crawl with Ctrl-C and a
  [checkpoint](self-healing.md#checkpoints), then run the same command
  to carry on. To try selectors on a page, use
  [`netweir shell`](shell.md).

Most of the downloader settings have a [setting](settings.md) of the
same meaning: `DOWNLOAD_TIMEOUT` is `timeout`, `REDIRECT_MAX_TIMES` is
`max_redirects`, `RETRY_TIMES` is `retries`, `RETRY_HTTP_CODES` is
`retry_http_codes`, and `HTTPAUTH_USER`, `HTTPAUTH_PASS` and
`HTTPAUTH_DOMAIN` are `http_auth=(user, password)` and
`http_auth_domain`. The request meta keys `download_timeout`,
`dont_redirect`, `redirect_ttl`, `http_user`, `http_pass`,
`http_auth_domain` and `proxy` do what they do in Scrapy. One difference:
`HTTPAUTH_DOMAIN=None`, which sends the login to every site, has no
equivalent, and `http_auth` without a domain is an error.

XMLFeedSpider and CSVFeedSpider are `netweir.XMLFeedSpider` and
`netweir.CSVFeedSpider`, with the same attributes and methods; see
[XML, feeds and CSV](xml.md). Selectors on XML, `register_namespace()`
and `remove_namespaces()` included, work as parsel's.

Item loaders carry over with a change of import, to
[`netweir.loader`](loaders.md): `ItemLoader`, `MapCompose`, `TakeFirst`
and the rest of the processors, nested loaders and context all work as in
Scrapy, on dicts, dataclasses, attrs classes and Scrapy Items. The
[differences](loaders.md#coming-from-scrapy) are few and deliberate.

FilesPipeline and ImagesPipeline become [`netweir.files` and
`netweir.images`](pipelines.md#downloading-files-and-images): the same fields, the same
results and the same layout in the store. Their settings are arguments:
`FILES_STORE` and `IMAGES_STORE` are `store`, `FILES_EXPIRES` (days) is
`expires` (seconds, or a `timedelta`), `IMAGES_THUMBS` is `thumbs`, and
`IMAGES_MIN_WIDTH` and `IMAGES_MIN_HEIGHT` are `min_size`. A store is a
directory or anything fsspec reaches, not FTP. There's no `file_path()`
or `get_media_requests()` to override: the names are always the SHA1 of
the URL, which is what keeps them inside the store. Scrapy's offsite
middleware now drops a file or image on a domain outside
`allowed_domains`; Netweir downloads it, since covers so often sit on a
CDN. Filter `file_urls` in your callback if you want Scrapy's
behaviour.

### Or keep Scrapy, and fetch with Netweir

Not ready to move a project over? Keep it on Scrapy and let Netweir do the
fetching. Two lines in `settings.py`:

```python
DOWNLOAD_HANDLERS = {
    "http": "netweir.scrapy.DownloadHandler",
    "https": "netweir.scrapy.DownloadHandler",
}
NETWEIR_PROFILE = "chrome"  # or "firefox", "safari", or a version
```

Every request then goes out as the profile's browser sends it, from the
TLS handshake to the order of the headers, and Scrapy carries on as
before. Its middlewares still do their jobs:

- redirects: each hop is sent as the browser sends the request a redirect
  makes, so a start URL that redirects still looks typed, and a form that
  answers with a 303 lands with a GET;
- cookies, kept by Scrapy's cookie middleware and sent once;
- retries: Netweir's errors arrive as Scrapy's own (`DownloadTimeoutError`,
  `DownloadConnectionRefusedError`, `CannotResolveHostError` and the
  rest), so they're retried as Scrapy's would be. A body over the size
  limit (`DownloadCancelledError`) or a request that can't be sent
  (`NotSupported`) isn't;
- proxies from `meta["proxy"]`, login included (sent as UTF-8), and
  `meta["proxy"] = None` for none at all: the system's proxy is never used
  behind Scrapy's back;
- `download_timeout`, and `DOWNLOAD_MAXSIZE` or `meta["download_maxsize"]`;
- AutoThrottle, which gets each response's `download_latency`.

The browser's own User-Agent and Accept-Encoding come from the profile;
Scrapy's `USER_AGENT` doesn't reach the site. Accept and Accept-Language
come from the profile too unless a request sets its own: a `JsonRequest`,
or a request with `Accept: application/json`, asks as a page's script
does, and gets its JSON. `meta["netweir_kind"]` (`"navigate"`, `"form"`
or `"fetch"`) chooses for a request that needs it. A body arrives already
decompressed. `DOWNLOAD_WARNSIZE` and `DOWNLOAD_FAIL_ON_DATALOSS` don't
apply: a body cut short is always an error. It needs Scrapy 2.15 or
later, on its default asyncio reactor.
