# Python API: Fetching

Every public name in this part of `netweir`, generated from the package itself. [The guide](fetching.md) shows them at work.

## `netweir.get`

```python
def get(
    url: str,
    profile: str = 'chrome',
    headers: Headers = None,
    proxy: str | None = None,
    timeout: float = 30.0,
    raise_on_block: bool = True,
    referer: str | None = None,
    max_size: int | None = None,
    **policy: Any,
) -> Page: ...
```

Fetches one page and waits for it. For many pages, use Client.

A page from bot protection (a Cloudflare challenge, a DataDome captcha
and the like) raises Blocked; pass ``raise_on_block=False`` to get it
as a page, with ``page.blocked`` naming the vendor. With ``referer``,
it's sent as following a link on that page. ``params``, ``auth``,
``allow_redirects`` (or ``follow_redirects``), ``max_redirects``,
``verify`` and ``http3`` work as in ``request``.

## `netweir.post`

```python
def post(url: str, **kwargs: Any) -> Page: ...
```

``request("POST", url, ...)``: ``form=``, ``json=`` or ``body=``.

## `netweir.request`

```python
def request(
    method: str,
    url: str,
    *,
    form: Any = None,
    json: Any = None,
    body: bytes | str | None = None,
    profile: str = 'chrome',
    headers: Headers = None,
    proxy: str | None = None,
    timeout: float = 30.0,
    raise_on_block: bool = True,
    referer: str | None = None,
    max_size: int | None = None,
    params: Params = None,
    auth: Auth = None,
    allow_redirects: bool = True,
    follow_redirects: bool | None = None,
    max_redirects: int = 20,
    verify: Verify = True,
    http3: bool = True,
) -> Page: ...
```

Sends any request and waits for the page. ``form`` is submitted as
a form (URL-encoded); ``json`` or a raw ``body`` as a page's script
would send it. ``referer`` is the page the request comes from; a form
or a script without one comes from the root of the target's site.

``params`` are added to the URL's query, as requests adds them.
``auth`` is a (user, password) login, sent as HTTP Basic to the URL's
origin and not past a redirect that leaves it; a login written into the
URL is used the same way. ``allow_redirects=False`` (or httpx's
``follow_redirects=False``) returns a redirect as the page; more than
``max_redirects`` is FetchError("too_many_redirects"). ``verify`` is
True, False (no certificate check), or the path of a PEM file of CA
certificates to trust in place of the bundled ones. ``http3=False``
keeps the request on TCP. A site offers HTTP/3 in a response and it's
later requests that move, so HTTP/3 shows on a Client, which keeps
what it learnt, more than in one call.

## `netweir.Client`

```python
class Client:
    def __init__(
        profile: str = 'chrome',
        proxy: str | None = None,
        timeout: float = 30.0,
        max_size: int | None = None,
        *,
        verify: Verify = True,
        max_redirects: int = 20,
        auth: Auth = None,
        storage_state: str | os.PathLike[str] | dict[str, Any] | None = None,
        http3: bool = True,
    ): ...
```

Fetches pages as one browser, reusing connections and cookies.

``profile`` names the browser to look like (``"chrome"`` is the newest
Chrome). ``timeout`` covers each request, in seconds. ``verify`` is
True, False (no certificate check), or the path of a PEM file of CA
certificates to trust in place of the bundled ones. ``max_redirects``
is how many redirects a request follows before it fails, and ``auth``
a (user, password) login every call sends unless it has its own.
``storage_state`` starts the client with the cookies of a storage state:
a path to a file ``storage_state()`` (here or in a browser context) or
Playwright saved, or its dict. ``cookies`` is the jar. ``http3=False``
keeps every request on TCP; otherwise a Firefox, Chrome or Safari
profile moves to HTTP/3 once a site offers it, as that browser does,
unless there's a proxy.

| Member | What it does |
|---|---|
| `get(url: str, headers: Headers = None, raise_on_block: bool = True, referer: str \| None = None, **policy: Any) -> Page` | Fetches one page. A block page raises Blocked unless ``raise_on_block=False``. With ``referer``, it's sent as following a link on that page. ``params``, ``auth``, ``allow_redirects`` (or ``follow_redirects``), ``max_redirects`` and ``timeout`` work as in ``request``. |
| `get_many(urls: Iterable[str], headers: Headers = None, return_exceptions: bool = False) -> list[Page \| BaseException]` | Fetches every URL concurrently and returns pages in the same order. With ``return_exceptions=True`` a failed URL gives its FetchError in place of a page instead of raising. |
| `post(url: str, **kwargs: Any) -> Page` | ``request("POST", url, ...)``. |
| `request(method: str, url: str, *, form: Any = None, json: Any = None, body: bytes \| str \| None = None, headers: Headers = None, referer: str \| None = None, raise_on_block: bool = True, params: Params = None, auth: Auth = None, allow_redirects: bool = True, follow_redirects: bool \| None = None, max_redirects: int \| None = None, timeout: float \| None = None) -> Page` | Sends any request. ``form`` is submitted as a form; ``json`` or a raw ``body`` as a page's script would send it. ``referer`` is the page it comes from. |
| `storage_state(path: str \| os.PathLike[str] \| None = None) -> dict[str, Any]` | The client's cookies as a storage state dict, in Playwright's form (``origins`` is empty: there's no localStorage over HTTP). With ``path``, also written there, readable by its owner alone. |
| `submit(form: Form, headers: Headers = None, raise_on_block: bool = True) -> Page` | Submits a form read with ``page.form()``, from its page. |

## `netweir.Request`

```python
class Request:
    def __init__(
        url: str,
        callback: Callable[..., Any] | str | None = None,
        priority: int = 0,
        headers: Headers = None,
        meta: dict[str, Any] = ...,
        dont_filter: bool = False,
        errback: Callable[..., Any] | str | None = None,
        depth: int = 0,
        browser: bool = False,
        method: str | None = None,
        form: Any = None,
        json: Any = None,
        body: bytes | str | None = None,
        referer: str | None = None,
        retry_post: bool = False,
        proxy: str | None = None,
        kind: str | None = None,
        content_type: str | None = None,
        timeout: float | None = None,
        max_redirects: int | None = None,
        allow_redirects: bool = True,
        auth: tuple[str, str] | None = None,
        cookies: Any = None,
        steps: list[Any] | None = None,
        cb_kwargs: dict[str, Any] = ...,
    ) -> None: ...
```

A page to fetch in a crawl, and what to do with it.

``callback`` is a function, or the name of a spider method, called with
the Page; it defaults to the spider's ``parse``. ``errback`` is called
with the Request and the FetchError when no response arrives. ``meta``
travels with the request and comes back as ``page.meta``.
``cb_kwargs`` are keyword arguments for the callback, as in Scrapy: it's
called as ``callback(page, **cb_kwargs)``, and they're ``page.cb_kwargs``
too; the errback doesn't get them. ``depth`` is
set by the crawl: 0 for a start request, one more than its page's for
a request a callback yields. ``browser=True`` fetches it in Chrome,
and the callback's ``page.browser`` is the page, open until the
callback returns.

``steps`` is what to do on the page in Chrome before the callback
sees it (see ``netweir.steps``): a list of step dicts, and functions
to call with the page. A request with steps is fetched in Chrome. They
take the place of the crawl's ``browser_steps``; ``steps=[]`` runs
none. What each did is in the callback's ``page.steps``.

``method`` and one of ``form``, ``json`` or ``body`` send something
other than a GET: ``form`` as a form submission (URL-encoded), ``json``
or a raw ``body`` as a page's script would send it. ``referer`` is the
page it comes from; ``page.follow`` sets it. A POST or PATCH that gets
a server error isn't retried, since the server may have acted on it,
unless ``retry_post=True``; nor is it ever handed to Chrome.

``proxy`` sends the request through that proxy, whatever the crawl's
``proxy_rotation``; ``""`` sends it direct, through no proxy at all.
When ``proxy`` isn't set, ``meta["proxy"]`` does the same, as in
Scrapy, None or ``""`` there meaning no proxy. Chrome has one proxy for all its pages, so it
doesn't apply to a request fetched there.

``timeout`` and ``max_redirects`` replace the crawl's for this request;
``allow_redirects=False`` hands the callback a redirect itself. ``auth``
is a (user, password) login sent as HTTP Basic to the request's own
origin, and dropped by a redirect that leaves it; a login written into
the URL becomes ``auth``. Scrapy's meta keys do the same when these
aren't set: ``download_timeout``, ``dont_redirect``, ``redirect_ttl``
(never above the crawl's limit), and ``http_user``, ``http_pass`` and
``http_auth_domain`` (a login for that domain and its subdomains, the
request's own host by default). None of them applies in Chrome.

| Member | What it does |
|---|---|
| `from_form` | A Request that submits a form on ``page``, as Scrapy's ``FormRequest.from_response`` does; the form is picked and filled as ``page.form()`` does it. |
| `replace(**changes: Any) -> Request` | A copy with ``changes``, as Scrapy's ``Request.replace``. |

## `netweir.Page`

```python
class Page:
    def __init__(
        response: Response,
        request: Request | None = None,
        root: Node | None = None,
        parse: tuple[float | None, bool] = (None, False),
    ): ...
```

A fetched page: the response, and the document parsed from it.

| Member | What it does |
|---|---|
| `article() -> Article` | The article on the page: its title, byline, publication date, lead image and language, from its structured data first and its HTML after, and the main content's text and HTML. Fields the page doesn't give are None. |
| `blocked` | The bot-protection vendor that blocked this request, or None. |
| `body` |  |
| `browser` |  |
| `cb_kwargs` | The cb_kwargs of the Request this page answers, which its callback was given; empty outside a crawl. |
| `chunks(max_chars: int = 2000, *, overlap: int = 0, main_only: bool = True) -> list[Chunk]` | The page's Markdown in pieces of at most ``max_chars`` characters, for retrieval: cut at its headings first, then between blocks, and code blocks and tables kept whole where they fit. ``overlap`` starts each chunk after the first in a section with up to that many characters from the end of the one before. With ``main_only`` (the default), only the main content's, or the whole page's when it has none. See ``Chunk``. |
| `css(query: str, track: str \| None = None) -> Selection` | A CSS query. ``track`` names the element so it's found again after a redesign breaks the query (see ``Selection.relocated``). |
| `depth` | Links followed from a start page to get here; 0 outside a crawl. |
| `encoding` | The encoding ``text`` was decoded with (``"UTF-8"``, ``"windows-1252"``). |
| `extract(item: type) -> dict` | ``item.extract(self)``: the Item (often one of ``netweir.auto``'s) found on this page. |
| `follow(url: str, callback=None, **kwargs) -> Request` | A Request for ``url``, resolved as ``urljoin`` does, sent as following a link on this page. |
| `follow_all(urls, callback=None, **kwargs) -> list[Request]` | ``follow`` for every URL in ``urls`` (a list or a Selection). |
| `form(query: str \| None = None, *, data: Mapping[str, Any] \| Iterable[tuple[str, Any]] \| None = None, files: Files \| None = None, click: str \| bool \| None = None, formid: str \| None = None, formname: str \| None = None, formnumber: int = 0) -> Form` | A form on this page, ready to submit as a browser would. |
| `headers` | Lowercase names. A header sent more than once has its values joined with ", ", except set-cookie, which keeps the last; use raw_headers for all of them. |
| `jmespath(expression: str) -> Any` | The body read as JSON and searched with a JMESPath expression, for JSON APIs. Needs the ``netweir[jmespath]`` extra. |
| `js_data(name: str \| None = None) -> Any` | Data the page keeps in its ``<script>`` elements, read as JavaScript (unquoted keys, single quotes, trailing commas and comments are all fine). |
| `markdown(main_only: bool = False) -> str \| None` | The page as Markdown, links and images absolute. With ``main_only=True``, only its main content (see ``main_content``), without the boilerplate inside it; None when there's no main content. |
| `meta` | The meta of the Request this page answers; empty outside a crawl. |
| `metadata() -> dict` | The structured data the page carries about itself: a dict with ``json_ld`` (a list of the JSON-LD blocks), ``microdata`` (a list of items, each with ``type``, ``id`` and ``properties``), ``opengraph``, ``twitter`` and ``dublin_core`` (dicts of their meta tags; a key given more than once has a list). Relative URLs are resolved against the page. |
| `outcome` | What the response means: ``"ok"``, ``"blocked"`` (by bot protection), ``"throttled"`` (429, or 503 with Retry-After), ``"payment_required"`` (402) or ``"http_error"``. |
| `page_type() -> str` | What the page holds, without being told: ``"product"``, ``"product-list"``, ``"job-posting"``, ``"job-posting-navigation"`` (a board or search of jobs), ``"article"``, ``"article-list"``, ``"forum-thread"``, ``"social-media-post"``, ``"business-place"``, ``"real-estate"``, ``"serp"``, or ``"other"`` when it looks like none of them. Pick the ``netweir.auto`` type to extract from it. |
| `raw_headers` | Every header as (name, value), in the order received, repeats included. Names are lowercase. |
| `records() -> Records \| None` | The page's main repeated region (table rows, cards, list entries) as a ``netweir.Records``: ``rows`` with named columns, and the selectors that find them. None when nothing repeats. |
| `replace(*, url: str \| None = None, status: int \| None = None, headers: Headers = None, body: bytes \| str \| None = None) -> Page` | A copy of the page with some of its response changed, as Scrapy's ``response.replace()``: for a feed spider's ``adapt_response``, say. A ``str`` body is encoded as Scrapy encodes one, in the encoding the copy's text will be decoded with (``encoding``), so a Content-Type charset or an XML declaration in the body still tells the truth; if that encoding can't hold the text, it's UTF-8, and the Content-Type's charset says so. The copy answers the same request and is parsed afresh. |
| `request` |  |
| `root` | The parsed document. Parsed on first use (in a crawl, an HTML page of 64 KiB or more comes parsed): as XML when the Content-Type says it's XML (``text/xml``, ``application/xml``, RSS, Atom and other ``+xml`` types but XHTML's), as HTML otherwise. ``netweir.parse(page.text, type="xml")`` reads any page as XML. |
| `status` |  |
| `steps` | For a page fetched in Chrome with steps, how each went: a dict with ``action``, ``status`` (``"ok"``, ``"failed"`` or ``"skipped"``), ``error``, ``elapsed`` (seconds) and ``result``: what an evaluate or a call returned, a screenshot's PNG bytes, the values a select_option chose, how many rounds a scroll loaded, the ``{"url", "status"}`` a wait_for_response or wait_for_navigation saw. Empty for any other page. |
| `text` | The body decoded the way a browser would choose the encoding. |
| `url` | The final URL, after redirects. |
| `urljoin(url: str) -> str` | ``url`` made absolute, against the page's ``<base href>`` if it has one and its URL otherwise, as a browser resolves links. |
| `version` |  |
| `xpath(query: str, track: str \| None = None, namespaces: Mapping[str, str] \| None = None, **variables: str \| int \| float \| bool) -> Selection` | An XPath 1.0 query; keyword arguments bind ``$variables``, and ``namespaces`` (prefix to URI) the prefixes it uses besides those registered with ``register_namespace``. ``track`` works as in ``css``. |

## `netweir.Form`

```python
class Form:
    def __init__(
        method: str,
        action: str,
        fields: list[tuple[str, str | File]],
        enctype: str = 'application/x-www-form-urlencoded',
        referer: str | None = None,
    ) -> None: ...
```

A form ready to submit: where to, how, the fields in the order the
browser would send them, and the page it's on.

Submit it with ``netweir.submit(form)`` or ``client.submit(form)``, or
in a crawl yield ``form.request(callback=...)``.

| Member | What it does |
|---|---|
| `encoded() -> tuple[str, bytes \| None, str \| None]` | The URL, body and Content-Type the browser would send: a GET form's fields go in the query string, replacing any there. |
| `request(callback: Any = None, **kwargs: Any) -> Request` | A crawl Request that submits this form. |

## `netweir.submit`

```python
def submit(
    form: Form,
    profile: str = 'chrome',
    headers: Headers = None,
    proxy: str | None = None,
    timeout: float = 30.0,
    raise_on_block: bool = True,
    max_size: int | None = None,
) -> Page: ...
```

Submits a form read with ``page.form()``, from its page. Use a
Client's ``submit`` to keep the cookies the page was fetched with.

## `netweir.File`

```python
class File:
    def __init__(
        filename: str = '',
        data: bytes = b'',
        content_type: str = 'application/octet-stream',
    ) -> None: ...
```

A file in a form's fields: what a file input sends. An input with
no file chosen is one with an empty name and no data, as browsers
send it.

## `netweir.page_url`

```python
def page_url() -> Field: ...
```

A field holding the URL of the page the item was read from.

## `netweir.FetchError`

A request failed before a response arrived.

``kind`` says why: ``"invalid"`` (bad URL, header or proxy),
``"timeout"``, ``"connect"``, ``"tls"``, ``"too_many_redirects"``,
``"body"`` (the connection broke mid-response), ``"too_large"`` (the
body passed the size limit), ``"step"`` (a browser request's step
failed, and said to fail the request) or ``"other"``.

For ``"step"``, ``steps`` is how each step went, as ``page.steps``
would have it: the one that failed, those before it, and those after
it skipped. It's empty for any other kind.

A subclass of `Exception`.

## `netweir.Blocked`

Bot protection turned the request away.

``vendor`` names it (``"cloudflare"``, ``"datadome"``, ``"akamai"``,
``"human"``, ``"kasada"``, ``"imperva"``, ``"aws-waf"``), ``kind`` says
how (``"challenge"``, ``"captcha"``, ``"block"`` or ``"rate_limit"``)
and ``page`` is the response that said so.

A subclass of `Exception`.

## `netweir.__version__`

The installed Netweir's version, as a string.
