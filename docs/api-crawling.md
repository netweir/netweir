# Python API: Crawling

Every public name in this part of `netweir`, generated from the package itself. [The guide](crawling.md) shows them at work.

## `netweir.Spider`

```python
class Spider:
    def __init__(): ...
```

Subclass this. Set ``start_urls`` (or override ``start``), write
``parse``, and run it with ``run()`` or ``await crawl()``.

To crawl a site from its sitemaps, set ``sitemap_urls`` to sitemaps or
to its robots.txt, which names them. ``sitemap_rules`` sends each page
to a callback by the first pattern (a regex) its URL matches;
``sitemap_follow`` says which sitemaps of an index to read.

A callback receives a Page and yields (or returns) items, which are
dicts or dataclasses, and Requests to follow. It can be an async
generator, a generator, a coroutine or a plain function.

| Member | What it does |
|---|---|
| `closed(reason: str) -> Any` | Called once the crawl has ended, however it ended: ``reason`` is ``finish_reason``, ``"error"`` after an exception or ``"interrupted"`` after Ctrl-C. Sync or async. |
| `crawl(output: Any = None) -> dict[str, int]` |  |
| `logger` | A logger named after the spider, as Scrapy's ``spider.logger``. |
| `on_block(request: Request, page: Page) -> Any` | Called when bot protection still blocked ``request`` after every retry, each with a new session. ``page.blocked`` names the vendor. Like a callback, it may yield items and Requests. By default it logs a warning. |
| `opened() -> Any` | Called before the first request is queued, after the middlewares and pipelines have been told. Sync or async; an exception here stops the crawl before anything is fetched. |
| `parse(page: Page) -> Any` |  |
| `run(output: Any = None) -> dict[str, int]` | Crawls to the end and returns the stats. ``output`` writes every item to a .jsonl, .json, .xml, .csv or .parquet file, local or a cloud URL (or is an exporter). |
| `sitemap_filter(entries: Iterable[dict[str, Any]]) -> Iterable[dict[str, Any]]` | Chooses which sitemap entries to crawl; all of them by default. Each is a dict with ``loc``, ``lastmod``, ``changefreq``, ``priority`` (None where the sitemap doesn't say) and ``alternates``. Applies to an index's entries too. |
| `start() -> AsyncIterator[Request]` | The first requests. An async generator by default; a plain generator or a list works too. By default, what ``start_requests()`` gives, as in Scrapy, so a spider written for Scrapy before 2.13, with only ``start_requests()``, works as it is. |
| `start_requests() -> Iterable[Request]` | Scrapy's older way to give the first requests, which the default ``start()`` yields: a generator or a list. By default, a request for each of ``start_urls``, then each of ``sitemap_urls``. |

## `netweir.Settings`

```python
class Settings:
    def __init__(
        profile: str = 'chrome',
        proxy: str | None = None,
        timeout: float = 30.0,
        max_response_size: int | None = 67108864,
        xml_recover: bool = False,
        parse_timeout: float | None = 10.0,
        concurrency: int = 64,
        per_domain: int = 8,
        obey_robots: bool = True,
        robots_agent: str = 'netweir',
        obey_tdmrep: bool = True,
        throttle: bool = True,
        start_delay: float = 1.0,
        min_delay: float = 0.0,
        max_delay: float = 60.0,
        target_concurrency: float = 1.0,
        max_depth: int | None = None,
        max_pages_per_domain: int | None = None,
        max_items: int | None = None,
        max_pages: int | None = None,
        max_errors: int | None = None,
        max_time: float | None = None,
        max_memory: int | None = None,
        memory_warning: int | None = None,
        retries: int = 3,
        backoff_base: float = 1.0,
        backoff_max: float = 60.0,
        retry_http_codes: tuple[int, ...] = (408, 429, 500, 502, 503, 504, 522, 524),
        max_redirects: int = 20,
        verify: bool | str | os.PathLike = True,
        http3: bool = True,
        http_auth: tuple[str, str] | None = None,
        http_auth_domain: str | None = None,
        saved_logins: tuple = (),
        proxies: tuple[str, ...] = (),
        proxy_rotation: str = 'on_block',
        proxy_failures: int = 3,
        proxy_cooldown: float = 60.0,
        breaker_window: int = 50,
        breaker_ratio: float = 0.3,
        breaker_pause: float = 300.0,
        checkpoint: str | None = None,
        queue: str | None = None,
        queue_key: str | None = None,
        queue_lease: float = 60.0,
        queue_idle: float | None = 30.0,
        cache: str | None = None,
        cache_expiry: float | None = None,
        deltafetch: str | None = None,
        deltafetch_reset: bool = False,
        warc: str | None = None,
        har: str | None = None,
        track_threshold: float = 0.75,
        fail_fast: bool = False,
        workers: int = 1,
        browser: str = 'off',
        browser_engine: str = 'chrome',
        browser_pages: int = 4,
        browser_block: tuple[str, ...] = (),
        browser_environment: Mapping[str, Any] | None = None,
        browser_worker_header_order: bool = False,
        browser_steps: tuple[dict[str, Any], ...] = (),
        browser_steps_max: float | None = 120.0,
        browser_upload_dir: str | None = None,
        stats_interval: float | None = 60.0,
        metrics_port: int | None = None,
        metrics_host: str = '127.0.0.1',
        metrics_allowed_hosts: tuple[str, ...] = (),
    ) -> None: ...
```

How a crawl behaves. Every field has a polite default.

## `netweir.Follow`

```python
class Follow:
    def __init__(
        css: str | None = None,
        *,
        xpath: str | None = None,
        navigation: type[Item] | None = None,
        part: str | None = None,
        extract: type[Item] | None = None,
        callback: Callable[..., Any] | str | None = None,
        follow: bool | None = None,
        priority: int = 0,
        allow: Iterable[str] = (),
        deny: Iterable[str] = (),
        allow_domains: Iterable[str] = (),
        deny_domains: Iterable[str] = (),
        browser: bool = False,
        steps: Iterable[Any] | None = None,
    ): ...
```

A link rule for a Spider's ``rules``.

Takes every link matched by ``css`` (or ``xpath``): a matched element's
``href``, or the strings themselves if the query asks for them
(``::attr(href)``, ``@href``). Links are resolved as a browser would.

The pages they lead to get ``extract``'s item taken from them, in Rust,
and are passed to ``callback`` if one is given. ``follow`` says whether
the rules apply again on those pages; it defaults to True for a rule with
neither ``extract`` nor ``callback``, and False otherwise, as in Scrapy.

``allow`` and ``deny`` are regexes matched against each absolute link:
a link is taken if it matches one of ``allow`` (or ``allow`` is empty)
and none of ``deny``. ``allow_domains`` and ``deny_domains`` do the same
by site, a domain covering its subdomains.

With ``navigation`` (a navigation item type from ``netweir.auto``,
such as ``netweir.auto.ProductNavigation``) in place of a query, the
links are one ``part`` of the item auto-extraction reads from the page:
the ``"items"`` it lists, its ``"next_page"``, or its
``"sub_categories"``. No selectors needed.

``browser=True`` fetches the pages it leads to in Chrome, so their item
and links come from the page as its scripts built it. ``steps`` is
what to do on each first (see ``netweir.steps``), in place of the
crawl's ``browser_steps``, and implies ``browser``. A call step among
them names a spider method, or is one: the rules run in Rust, which
holds the name.

| Member | What it does |
|---|---|
| `allow` |  |
| `allow_domains` |  |
| `browser` |  |
| `callback` |  |
| `deny` |  |
| `deny_domains` |  |
| `extract` |  |
| `follow` |  |
| `kind` |  |
| `priority` |  |
| `query` |  |
| `steps` |  |
| `when` |  |

## `netweir.Extract`

```python
class Extract:
    def __init__(item: type[Item], *, when: str | None = None): ...
```

A rule for a Spider's ``rules`` that takes ``item`` from the pages
the rules run on (the start pages, and those rules follow), rather
than from pages links lead to. With ``when``, a page type
(``"product"``, ``"article"``, ...; see ``Page.page_type``), only
from pages of that type. A page a rule already took an item from
gives no second one.

| Member | What it does |
|---|---|
| `allow` |  |
| `allow_domains` |  |
| `browser` |  |
| `callback` |  |
| `deny` |  |
| `deny_domains` |  |
| `extract` |  |
| `follow` |  |
| `kind` |  |
| `priority` |  |
| `query` |  |
| `steps` |  |
| `when` |  |

## `netweir.Item`

```python
class Item:
    def __init__(): ...
```

Subclass this and give it fields::

    class Book(netweir.Item):
        title = netweir.css("h1::text")
        price = netweir.css(".price_color::text", re=r"[\d.]+", into=float)

Use it in a rule (``netweir.Follow(..., extract=Book)``) or call
``Book.extract(page)`` in a callback. Items come out as dicts, with
keys in the order the fields are written.

| Member | What it does |
|---|---|
| `extract` | The item found in a Page or below a Node. ``url`` is the page's address, which a Node's relative links are relative to; a Page knows its own. |

## `netweir.Route`

```python
class Route:
    def __init__(): ...
```

A request held in Chrome until a route handler decides about it:
`abort()`, `continue_()` or `fulfill()`, once. One the handler leaves
undecided goes on unchanged when the handler returns.

| Member | What it does |
|---|---|
| `abort() -> Awaitable[None]` | Fails the request; the page sees a network error. |
| `continue_(url: str \| None=None, method: str \| None=None, headers: dict[str, str] \| Sequence[tuple[str, str]] \| None=None, body: bytes \| str \| None=None) -> Awaitable[None]` | Lets the request go on, changed as asked. `headers` replace all the request's headers. |
| `fulfill(status: int=200, headers: dict[str, str] \| Sequence[tuple[str, str]] \| None=None, body: bytes \| str \| None=None, json: Any=None) -> Awaitable[None]` | Answers the request without it leaving Chrome. `json` is sent as JSON, with an application/json content type unless `headers` give one. |
| `handled` | Whether it's been aborted, continued or fulfilled. |
| `request` |  |

## `netweir.steps`

Steps: what to do on a page in Chrome before its callback sees it.

Give a request a list of them and it's fetched in Chrome, where they run
in order once the page has loaded::

    from netweir import steps

    yield netweir.Request(
        "https://shop.example/catalogue",
        steps=[
            steps.click("#accept-cookies", timeout=3, on_error="continue"),
            steps.click("button.load-more"),
            steps.wait_for("li.product:nth-child(40)"),
        ],
    )

Each function here gives a plain dict, ``{"action": "click", "selector":
...}``, so a step list is JSON: it's kept in a checkpoint and sent through
a shared queue as the request is. Writing the dicts yourself does the same.

Selectors are CSS, XPath after ``xpath=``, or ``text=`` and ``role=``. Every step takes
``timeout``, in seconds (the browser's 30 by default, a day at most),
and ``on_error``: ``"fail"`` (the default) fails the request, so its
errback gets a ``FetchError`` of kind ``"step"``; ``"continue"`` notes the
error and goes on; ``"stop"`` skips the steps after it and hands the
callback the page as it is. Steps that find an element take ``frame``,
``{"name": ...}`` and/or ``{"url": glob}``, to act in an ``<iframe>``.

What each step did is in ``page.steps``: a dict per step with ``action``,
``status`` (``"ok"``, ``"failed"`` or ``"skipped"``), ``error``,
``elapsed`` (seconds) and ``result``.

Names in it: `answer_dialogs`, `call`, `check`, `click`, `double_click`, `evaluate`, `fill`, `hover`, `pdf`, `press`, `screenshot`, `scroll`, `select_option`, `set_input_files`, `type`, `uncheck`, `wait`, `wait_for`, `wait_for_navigation`, `wait_for_response`.

## `netweir.Stats`

```python
class Stats:
    def __init__(read: Callable[[], dict[str, Any]] | None = None): ...
```

A crawl's stats: read-only, a fresh snapshot at every read while
the crawl runs, and its final stats once it has ended. Scrapy's stats
collector methods work on it, and the writing ones keep stats of the
spider's own beside Netweir's.

It's a dict, as ``spider.stats`` always was: once the crawl has ended
it holds the final stats, so json.dumps, pickle and copy see them.
While the crawl runs only its methods are live; ``get_stats()`` gives
a plain dict to hand to anything else.

| Member | What it does |
|---|---|
| `clear(*args: Any, **kwargs: Any) -> Any` |  |
| `copy() -> dict[str, Any]` | Return a shallow copy of the dict. |
| `get(key: str, default: Any = None) -> Any` | Return the value for key if key is in the dictionary, else default. |
| `get_stats(spider: Any = None) -> dict[str, Any]` |  |
| `get_value(key: str, default: Any = None, spider: Any = None) -> Any` |  |
| `inc_value(key: str, count: Any = 1, start: Any = 0, spider: Any = None) -> None` |  |
| `items()` | Return a set-like object providing a view on the dict's items. |
| `keys()` | Return a set-like object providing a view on the dict's keys. |
| `max_value(key: str, value: Any, spider: Any = None) -> None` |  |
| `min_value(key: str, value: Any, spider: Any = None) -> None` |  |
| `pop(*args: Any, **kwargs: Any) -> Any` |  |
| `popitem(*args: Any, **kwargs: Any) -> Any` |  |
| `set_value(key: str, value: Any, spider: Any = None) -> None` |  |
| `setdefault(*args: Any, **kwargs: Any) -> Any` |  |
| `update(*args: Any, **kwargs: Any) -> Any` |  |
| `values()` | Return an object providing a view on the dict's values. |

## `netweir.Checks`

```python
class Checks:
    def __init__(
        min_items: int | None = None,
        max_error_rate: float | None = None,
        max_invalid: float | None = None,
        coverage: dict[str, float] | None = None,
        finish_reasons: tuple[str, ...] | None = None,
    ) -> None: ...
```

Checks a crawl once it has ended; each is off unless given.

``min_items``: at least this many items. ``max_error_rate``: failed
fetches and callback errors, out of pages fetched or served plus failed
fetches.
``max_invalid``: items that failed ``validate``, out of those it
checked. ``coverage``: {field: fraction of items it's present and not
empty in}. ``finish_reasons``: the reasons the crawl may end for, such
as ("finished",).

## `netweir.validate`

```python
class validate:
    def __init__(schema: Any, drop: bool = True): ...
```

A pipeline stage that checks each item against ``schema``: a JSON
Schema (a dict, which needs the jsonschema package) or a dataclass.

In a crawl, an item that fails is dropped and counted as
``items_invalid``, or with ``drop=False`` kept with its errors in an
``_errors`` field (a dict item's). Each error is counted against its
field in ``spider.invalid_fields``. On its own, the stage returns the
item, or None if it fails; ``errors(item)`` says why.

| Member | What it does |
|---|---|
| `errors(item: Any) -> list[str]` | What's wrong with ``item``, as "field: message" strings. |
| `problems(item: Any) -> list[tuple[str, str]]` | (field, what's wrong) for each error; none for a valid item. |

## `netweir.Queue`

```python
class Queue:
    def __init__(url, key): ...
```

A crawl's shared queue in Redis, from outside the crawl: to feed it
URLs, see how it stands, or clear it.

| Member | What it does |
|---|---|
| `clear() -> None` | Deletes the crawl's keys: its queue, what processes hold, and its seen set, so the next crawl under the key starts afresh. |
| `push(urls: list[str], priority: int=0, dont_filter: bool=False) -> int` | Queues each URL as a start request: depth 0, the spider's default callback, and through the spider's middlewares in the process that takes it. One seen before is left out unless `dont_filter`. Returns how many were queued. |
| `status() -> dict[str, int]` | {"waiting", "held", "processes", "seen", "queued"}: requests waiting, leased and not finished, processes on record, fingerprints seen, and requests ever queued. |

## `netweir.QueueError`

A crawl's shared queue in Redis couldn't be reached, or answered
with an error, or was lost for longer than ``queue_lease``.

A subclass of `ConnectionError`.

## `netweir.Records`

```python
class Records:
    def __init__(
        selector: str,
        columns: list[dict[str, str]],
        rows: list[dict[str, str | None]],
    ) -> None: ...
```

A page's main repeated region: table rows, cards or list entries.

``rows`` holds a dict per row with every column, a string or None
where the row lacks it. ``columns`` lists each column's ``name`` and
the ``selector`` that finds it inside a row (``::attr()`` for links
and images), and ``selector`` finds the rows on the page.

## `netweir.export`

Exporters: pipeline stages that write every item to a file.

    class Books(netweir.Spider):
        pipelines = [drop_out_of_stock, netweir.export.jsonl("books.jsonl")]

Serialising happens in Rust. A crawl opens its exporters when it starts
and closes them when it ends; each run writes the file afresh, except a run
that resumes from a checkpoint, or one with ``deltafetch``, which adds to it. Used on its own, an
exporter opens its file at the first item; close it to finish the file.

A path such as ``s3://bucket/books.jsonl`` is written locally and uploaded
through fsspec when the file is finished. ``batch=N`` starts a new file
every N items, named by ``{batch}`` (and ``{time}``) in the path.
``field_names="zyte"`` writes keys in the common item schema's camelCase.

## `netweir.files`

```python
class files:
    def __init__(
        store: Any,
        *,
        urls_field: str = 'file_urls',
        result_field: str = 'files',
        expires: float | datetime.timedelta | None = datetime.timedelta(days=90),
        per_jar: bool = False,
    ): ...
```

A pipeline stage that downloads the URLs an item lists in
``urls_field`` through the crawl, stores each under
``full/<sha1 of the URL>.<ext>`` in ``store`` (a directory, or an
fsspec URL such as ``s3://bucket/files``), and sets ``result_field``
to a list of ``{"url", "path", "checksum", "status"}``, one for each
file it has. A file stored less than ``expires`` ago (seconds, or a
timedelta; None for never) isn't fetched again. A download that fails
is logged and left out; the item goes on either way. Each file is
fetched in the cookie jar of the request whose page gave the item;
with ``per_jar``, a named jar's copy is fetched and stored apart, at
``full/<sha1 of the jar's name, a NUL and the URL>.<ext>``.

| Member | What it does |
|---|---|
| `process_item(item: Any, spider: Any) -> Any` |  |

## `netweir.images`

```python
class images:
    def __init__(
        store: Any,
        *,
        urls_field: str = 'image_urls',
        result_field: str = 'images',
        thumbs: dict[str, tuple[int, int]] | None = None,
        min_size: tuple[int, int] | None = None,
        max_pixels: int = 25000000,
        expires: float | datetime.timedelta | None = datetime.timedelta(days=90),
        per_jar: bool = False,
    ): ...
```

``files`` for images: each is converted to an RGB JPEG at
``full/<sha1>.jpg``, with a thumbnail at ``thumbs/<name>/<sha1>.jpg``
for each of ``thumbs`` (name to the (width, height) it fits in, aspect
ratio kept). An image narrower or shorter than ``min_size``
((width, height)) is skipped, and one of more than ``max_pixels``
fails rather than be decoded. Two are converted at once. ``per_jar``
is as for ``files``. Needs Pillow: ``pip install 'netweir[images]'``.

| Member | What it does |
|---|---|
| `process_item(item: Any, spider: Any) -> Any` |  |

## `netweir.loader`

Item loaders, as Scrapy's (the itemloaders package): collect values for
an item's fields from queries and plain values, clean them with input
processors as they come in, and settle each field with an output processor
when the item is loaded.

    from netweir.loader import ItemLoader, MapCompose, TakeFirst

    class ProductLoader(ItemLoader):
        default_output_processor = TakeFirst()
        name_in = MapCompose(str.strip)

    loader = ProductLoader(response=page)
    loader.add_css("name", "h1::text")
    loader.add_xpath("price", "//p[@class='price']/text()", re=r"[\d.]+")
    item = loader.load_item()

Written for Netweir's selectors (a Page, a Node or a Selection) and with no
dependencies; parsel selectors and Scrapy responses work too. Items can be
dicts, dataclasses, attrs classes or Scrapy Items. See docs/loaders.md.

Names in it: `Compose`, `Identity`, `ItemLoader`, `Join`, `MapCompose`, `SelectJmes`, `TakeFirst`.

## `netweir.signals`

The signals a crawl sends, by the names Scrapy gives them, for
``crawler.signals.connect(handler, signal=netweir.signals.spider_idle)``.

A component can also hear one by having a method of its name; see
docs/crawling.md. Each is its name as a string, so ``"spider_idle"``
works as well, and so do Scrapy's own objects from ``scrapy.signals``.

## `netweir.templates`

Ready-made crawls: a shop's products, a site's articles, a board's
jobs, or a docs site's pages in chunks for retrieval, from a URL, without
selectors. They're declarative spiders, so
Netweir runs them in Rust, and you can subclass them like any Spider.

``strategy`` decides how far the crawl goes:

- ``"navigation"``: from the start pages, follow sub-categories and next
  pages, and take every item they list.
- ``"pagination_only"``: only the start listing and its next pages.
- ``"full"``: navigation, plus every link on the site; any page that is
  an item gives one, so items no listing shows are found too.
- ``"direct_item"``: the start URLs are items; nothing is followed.
- ``"automatic"`` (the default): ``"full"`` when a start URL is a site's
  home page, ``"navigation"`` otherwise.

Crawls stay on the start URLs' sites. Limit them with the usual settings
(``max_pages``, ``max_items``, ``max_depth``).

## `netweir.repair`

Repair proposals for tracked selectors, from a language model.

When a tracked selector stops matching and similarity can't find the element
(or finds it, which still means the selector is broken), the page goes to a
model with the old selector and what the element used to look like, and the
model proposes a new selector::

    class Books(netweir.Spider):
        repair = netweir.repair.llm(model="claude-opus-5-5", report="repairs.jsonl")

Every proposal is checked on the page: does it parse, what does it find, and
how much is that like the old element. Proposals are logged, kept on
``spider.repairs`` and, with ``report``, appended to a JSON Lines file. None
is ever applied: changing the spider is yours to decide.

Any model will do: ``complete`` is a function that takes the prompt and
returns the reply. ``model`` is for the default, Anthropic's API (``pip
install anthropic``, and ``ANTHROPIC_API_KEY`` set).

What is sent: the page's HTML with scripts, styles and comments removed (up
to 40,000 characters), its URL, the old selector and what the element used
to look like. Pages can hold things you'd rather not send (form tokens,
personal data); pass a ``complete`` that redacts them, or runs a local
model, if that matters. The report file records the full URL.

## `netweir.CSVFeedSpider`

```python
class CSVFeedSpider:
    def __init__(): ...
```

A spider for CSV feeds: each row goes to ``parse_row(page, row)``,
which you write, as a dict keyed by the headers. Scrapy's
CSVFeedSpider.

``delimiter`` and ``quotechar`` default to ``,`` and ``"``. Without
``headers``, the first row names the columns. A row with more or fewer
fields than there are headers is skipped, with a warning.
``adapt_response`` and ``process_results`` work as on XMLFeedSpider.

| Member | What it does |
|---|---|
| `adapt_response(page: Page) -> Page` | The page to read, given the page fetched. Unchanged by default. |
| `closed(reason: str) -> Any` | Called once the crawl has ended, however it ended: ``reason`` is ``finish_reason``, ``"error"`` after an exception or ``"interrupted"`` after Ctrl-C. Sync or async. |
| `crawl(output: Any = None) -> dict[str, int]` |  |
| `logger` | A logger named after the spider, as Scrapy's ``spider.logger``. |
| `on_block(request: Request, page: Page) -> Any` | Called when bot protection still blocked ``request`` after every retry, each with a new session. ``page.blocked`` names the vendor. Like a callback, it may yield items and Requests. By default it logs a warning. |
| `opened() -> Any` | Called before the first request is queued, after the middlewares and pipelines have been told. Sync or async; an exception here stops the crawl before anything is fetched. |
| `parse(page: Page) -> AsyncIterator[Any]` |  |
| `process_results(page: Page, results: list[Any]) -> list[Any]` | The results to keep of what ``parse_row`` gave for one row. All of them by default. |
| `run(output: Any = None) -> dict[str, int]` | Crawls to the end and returns the stats. ``output`` writes every item to a .jsonl, .json, .xml, .csv or .parquet file, local or a cloud URL (or is an exporter). |
| `sitemap_filter(entries: Iterable[dict[str, Any]]) -> Iterable[dict[str, Any]]` | Chooses which sitemap entries to crawl; all of them by default. Each is a dict with ``loc``, ``lastmod``, ``changefreq``, ``priority`` (None where the sitemap doesn't say) and ``alternates``. Applies to an index's entries too. |
| `start() -> AsyncIterator[Request]` | The first requests. An async generator by default; a plain generator or a list works too. By default, what ``start_requests()`` gives, as in Scrapy, so a spider written for Scrapy before 2.13, with only ``start_requests()``, works as it is. |
| `start_requests() -> Iterable[Request]` | Scrapy's older way to give the first requests, which the default ``start()`` yields: a generator or a list. By default, a request for each of ``start_urls``, then each of ``sitemap_urls``. |

## `netweir.XMLFeedSpider`

```python
class XMLFeedSpider:
    def __init__(): ...
```

A spider for XML feeds: each element named ``itertag`` goes to
``parse_node(page, node)``, which you write, and which returns (or
yields) items and Requests. Scrapy's XMLFeedSpider.

``iterator`` says how the feed is read:

- ``"iternodes"`` (the default) reads one node at a time, so a large
  feed never has to be in memory whole. Each node is a document of its
  own: ``node.xpath("..")`` finds nothing above it, as in Scrapy.
- ``"xml"`` parses the whole feed as XML first.
- ``"html"`` parses it as HTML, for markup too broken to be XML. HTML
  parsing loses what's inside a ``<link>``, which RSS uses for URLs.

``namespaces`` lists ``(prefix, uri)`` pairs, registered on every node
so its queries can use the prefixes, and usable in ``itertag``
(``"n:url"``). A prefix in ``itertag`` that isn't listed means what the
feed itself declares it to mean. As in XPath, a tag without a prefix is
in no namespace: an Atom feed's entries need one.

Each node goes to ``parse_node`` as a Selection of one, as Scrapy hands
over a Selector: ``node.xpath()``, ``node.css()``, ``node.get()``,
``node.attrib``, ``node.re()`` and ``node.register_namespace()`` work.

``recover = True`` reads broken XML in recover mode (see
``netweir.parse``); ``None``, the default, follows
``Settings.xml_recover``.

``adapt_response(page)`` can change the page before it's read and must
return a Page (``page.replace(body=...)`` makes one).
``process_results(page, results)`` sees what each node gave, as a
list, and returns the list to keep. Any of the three can be async.

| Member | What it does |
|---|---|
| `adapt_response(page: Page) -> Page` | The page to read, given the page fetched. Unchanged by default. |
| `closed(reason: str) -> Any` | Called once the crawl has ended, however it ended: ``reason`` is ``finish_reason``, ``"error"`` after an exception or ``"interrupted"`` after Ctrl-C. Sync or async. |
| `crawl(output: Any = None) -> dict[str, int]` |  |
| `logger` | A logger named after the spider, as Scrapy's ``spider.logger``. |
| `on_block(request: Request, page: Page) -> Any` | Called when bot protection still blocked ``request`` after every retry, each with a new session. ``page.blocked`` names the vendor. Like a callback, it may yield items and Requests. By default it logs a warning. |
| `opened() -> Any` | Called before the first request is queued, after the middlewares and pipelines have been told. Sync or async; an exception here stops the crawl before anything is fetched. |
| `parse(page: Page) -> AsyncIterator[Any]` |  |
| `process_results(page: Page, results: list[Any]) -> list[Any]` | The results to keep of what ``parse_node`` gave for one node. All of them by default. |
| `run(output: Any = None) -> dict[str, int]` | Crawls to the end and returns the stats. ``output`` writes every item to a .jsonl, .json, .xml, .csv or .parquet file, local or a cloud URL (or is an exporter). |
| `sitemap_filter(entries: Iterable[dict[str, Any]]) -> Iterable[dict[str, Any]]` | Chooses which sitemap entries to crawl; all of them by default. Each is a dict with ``loc``, ``lastmod``, ``changefreq``, ``priority`` (None where the sitemap doesn't say) and ``alternates``. Applies to an index's entries too. |
| `start() -> AsyncIterator[Request]` | The first requests. An async generator by default; a plain generator or a list works too. By default, what ``start_requests()`` gives, as in Scrapy, so a spider written for Scrapy before 2.13, with only ``start_requests()``, works as it is. |
| `start_requests() -> Iterable[Request]` | Scrapy's older way to give the first requests, which the default ``start()`` yields: a generator or a list. By default, a request for each of ``start_urls``, then each of ``sitemap_urls``. |

## `netweir.CloseSpider`

Raised in a callback, an errback, ``start()`` or a ``spider_idle``
handler to end the crawl, with ``reason`` as its ``finish_reason``.
Scrapy's own CloseSpider works too.

A subclass of `Exception`.

## `netweir.DontCloseSpider`

Raised in a ``spider_idle`` handler to keep the crawl open with
nothing to do; the signal comes again a few seconds later. Scrapy's own
DontCloseSpider works too.

A subclass of `Exception`.

## `netweir.DropItem`

Raised in a pipeline to drop the item, as returning None does. Scrapy
pipelines drop items this way; Scrapy's own DropItem works too.

A subclass of `Exception`.

## `netweir.IgnoreRequest`

Raised in a middleware to drop the request or page it was given.
Scrapy middlewares drop requests this way; Scrapy's own IgnoreRequest
works too.

A subclass of `Exception`.

## `netweir.NotConfigured`

Raised in a component's ``from_crawler`` (or its ``__init__``) to
leave it out of the crawl. Scrapy's own NotConfigured works too.

A subclass of `Exception`.
