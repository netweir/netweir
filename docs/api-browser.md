# Python API: Browser

Every public name in this part of `netweir`, generated from the package itself. [The guide](browser.md) shows them at work.

## `netweir.browser`

```python
class browser:
    def __init__(
        executable: str | os.PathLike[str] | None = None,
        *,
        headless: bool = True,
        args: Sequence[str] = (),
        timeout: float = 30.0,
        proxy: str | None = None,
        connect: str | None = None,
        user_data_dir: str | os.PathLike[str] | None = None,
        dialog_pause: tuple[float, float] = (0.5, 1.5),
        environment: Environment | None = None,
        worker_header_order: bool = False,
        engine: "Literal['chrome', 'firefox']" = 'chrome',
        stealth: bool = True,
    ): ...
```

Starts Chrome, or Firefox with ``engine="firefox"``. Use it either way:

.. code-block:: python

    async with netweir.browser() as b:
        page = await b.new_page()

    b = await netweir.browser()
    ...
    await b.close()

Without ``executable``, it uses ``$NETWEIR_CHROME``, then the newest
Chrome ``netweir install chrome`` installed, then the usual install
paths for Chrome, Chrome for Testing and Chromium. ``timeout``
(seconds) is the default limit for navigations and actions. ``proxy``
(``http://``, ``https://`` or ``socks5://``; Firefox takes
``socks4://`` too) carries everything the browser fetches; an HTTP(S)
proxy's URL may hold a login, a SOCKS proxy's can't.

``connect`` drives a browser that's already running instead of
starting one: a ``ws://`` DevTools URL, or ``http://host:port``.
Closing it closes the pages Netweir opened and leaves the browser
running.

``user_data_dir`` is a profile directory to keep: cookies and storage
survive to the next launch with the same directory, and it's never
deleted. A leading ``~`` is your home directory. Pages from ``new_page()`` then share that profile.
Chrome's "Preload pages" setting is turned off in it, and stays off.
Google Chrome's own default profile is refused: Chrome won't be
driven with it. Use a copy, or Chrome for Testing.

``dialog_pause`` is how long, in seconds, a person takes to react:
no dialog is answered sooner after it opened, and a tab brought back
to the front waits as long before it's used, a time picked between
the two each time. Shorter is faster, and a page that times how long
``confirm()`` kept it waiting can tell.

``environment`` is every page's environment, with the keys
``new_context()`` takes (``device``, ``viewport``, ``locale``,
``timezone_id`` and the rest), unless a context or page says
otherwise. Given here, a screen, pixel ratio, user agent and language
are Chrome's own from the start, so even service workers agree.

``engine="firefox"`` starts the Firefox ``netweir install firefox``
installed (or ``$NETWEIR_FIREFOX``) instead. Pages can't tell it's
driven, as with Chrome. ``stealth=False`` drives any Firefox in its
automation mode, which pages can tell (``navigator.webdriver`` is
true); it's the only way to drive a Firefox Netweir didn't install.
Firefox has no ``connect`` or ``worker_header_order``, and
a ``user_data_dir`` must be a profile Netweir made: those raise.

``worker_header_order=True`` sends each dedicated and shared worker's
script request with its headers in Chrome's own order, which the user
agent override every page has otherwise changes (User-Agent comes
early), and a server reading header order can see. It's off by
default because it pauses every request of every page: a page with
300 subresources took 118 ms to load where it took 93, and one with
frames and workers took 292 ms where it took 200.

## `netweir.Browser`

```python
class Browser:
    def __init__(): ...
```

A running Chrome or Firefox. Closing it closes every page.

| Member | What it does |
|---|---|
| `close() -> Awaitable[None]` |  |
| `closed` |  |
| `engine` | Which browser this is: "chrome" or "firefox". |
| `methods_sent() -> list[str]` | Every DevTools method sent so far. |
| `new_context(storage_state: str \| os.PathLike[str] \| dict[str, Any] \| None=None, *, device: str \| None=None, viewport: Size \| None=None, screen: Size \| None=None, device_scale_factor: float \| None=None, is_mobile: bool \| None=None, has_touch: bool \| None=None, locale: str \| None=None, timezone_id: str \| None=None, geolocation: Geolocation \| None=None, permissions: list[str] \| None=None, color_scheme: Literal['light', 'dark', 'no-preference'] \| None=None, reduced_motion: Literal['reduce', 'no-preference'] \| None=None, forced_colors: Literal['active', 'none'] \| None=None, contrast: Literal['more', 'no-preference'] \| None=None, extra_http_headers: dict[str, str] \| None=None, offline: bool \| None=None, user_agent: str \| None=None, init_scripts: list[str] \| None=None) -> Awaitable[BrowserContext]` | A context whose pages share cookies and storage. `storage_state` (a path to a file `storage_state()` or Playwright saved, or its dict) starts it with those cookies and localStorage. Keyword arguments give its pages' environment: `device`, `viewport`, `screen`, `device_scale_factor`, `is_mobile`, `has_touch`, `locale`, `timezone_id`, `geolocation`, `permissions`, `color_scheme`, `reduced_motion`, `extra_http_headers`, `offline`, `user_agent` and `init_scripts`. |
| `new_page(*, device: str \| None=None, viewport: Size \| None=None, screen: Size \| None=None, device_scale_factor: float \| None=None, is_mobile: bool \| None=None, has_touch: bool \| None=None, locale: str \| None=None, timezone_id: str \| None=None, geolocation: Geolocation \| None=None, permissions: list[str] \| None=None, color_scheme: Literal['light', 'dark', 'no-preference'] \| None=None, reduced_motion: Literal['reduce', 'no-preference'] \| None=None, forced_colors: Literal['active', 'none'] \| None=None, contrast: Literal['more', 'no-preference'] \| None=None, extra_http_headers: dict[str, str] \| None=None, offline: bool \| None=None, user_agent: str \| None=None, init_scripts: list[str] \| None=None) -> Awaitable[BrowserPage]` | A page in a context of its own: it shares no cookies or storage. Keyword arguments give its environment, as `new_context` takes them. |
| `start_tracing(*, categories: Sequence[str] \| None=None, screenshots: bool=False) -> Awaitable[None]` | Starts recording what the whole browser does, for `stop_tracing`. |
| `stealth` | Whether pages can't tell the browser is driven: false only for a Firefox launched with `stealth=False`, in automation mode. |
| `stop_tracing(path: str \| os.PathLike[str] \| None=None) -> Awaitable[bytes]` | Stops recording: the trace's JSON as bytes, also written to `path` if given. |
| `version` | The browser's version, such as "Chrome/154.0.8037.98" or "Firefox/159.0.1". |

## `netweir.BrowserContext`

```python
class BrowserContext:
    def __init__(): ...
```

Pages that share cookies and storage.

| Member | What it does |
|---|---|
| `add_init_script(script: str \| None=None, *, path: str \| os.PathLike[str] \| None=None) -> Awaitable[None]` | Runs a script (or the file at `path`) in every document of every page of the context, before the document's own scripts. |
| `clear_permissions() -> Awaitable[None]` | Takes back every permission granted in the context. |
| `close() -> Awaitable[None]` | Closes the context and every page in it. |
| `cookies() -> Awaitable[list[dict[str, Any]]]` |  |
| `grant_permissions(permissions: list[str], origin: str \| None=None) -> Awaitable[None]` | Grants permissions (such as "geolocation") to every page of the context, for `origin` or for every origin. |
| `new_page(*, device: str \| None=None, viewport: Size \| None=None, screen: Size \| None=None, device_scale_factor: float \| None=None, is_mobile: bool \| None=None, has_touch: bool \| None=None, locale: str \| None=None, timezone_id: str \| None=None, geolocation: Geolocation \| None=None, permissions: list[str] \| None=None, color_scheme: Literal['light', 'dark', 'no-preference'] \| None=None, reduced_motion: Literal['reduce', 'no-preference'] \| None=None, forced_colors: Literal['active', 'none'] \| None=None, contrast: Literal['more', 'no-preference'] \| None=None, extra_http_headers: dict[str, str] \| None=None, offline: bool \| None=None, user_agent: str \| None=None, init_scripts: list[str] \| None=None) -> Awaitable[BrowserPage]` | A page of the context. Keyword arguments change its environment from the context's, as `Browser.new_context` takes them, except `timezone_id` and `locale`, which are the context's. |
| `route(pattern: str \| re.Pattern[str] \| Callable[[str], Any], handler: Callable[[Route], Any]) -> Awaitable[None]` | Routes every page of the context: each request whose URL matches `pattern` (a glob, a compiled regex, or a callable taking the URL) goes to `handler`, called with a Route to decide about. |
| `route_from_har(path: str \| os.PathLike[str], *, url: str \| re.Pattern[str] \| Callable[[str], Any]='**/*', not_found: Literal['abort', 'fallback']='abort') -> Awaitable[None]` | Answers requests from the HAR file at `path`, with nothing sent to the network. A request it doesn't hold fails, or with `not_found="fallback"` goes on as usual. |
| `set_cookies(cookies: list[dict[str, Any]]) -> Awaitable[None]` |  |
| `set_extra_http_headers(headers: dict[str, str]) -> Awaitable[None]` | Headers every page of the context sends with every request, after Chrome's own. |
| `set_geolocation(geolocation: Geolocation \| None) -> Awaitable[None]` | Where every page of the context is, as {"latitude", "longitude", "accuracy"}; None for Chrome's own idea, which is nowhere. |
| `set_offline(offline: bool) -> Awaitable[None]` | Takes every page of the context off the network, or back on. |
| `storage_state(path: str \| os.PathLike[str] \| None=None) -> Awaitable[dict[str, Any]]` | The context's cookies and the localStorage of every origin its pages loaded, as a dict in Playwright's storage state form; with `path`, also written there, readable by its owner alone. |
| `unroute(pattern: str \| re.Pattern[str] \| Callable[[str], Any], handler: Callable[[Route], Any] \| None=None) -> Awaitable[None]` | Removes the routes with `pattern` (only the one with `handler`, if given). |

## `netweir.BrowserPage`

```python
class BrowserPage:
    def __init__(): ...
```

A page in Chrome.

| Member | What it does |
|---|---|
| `add_init_script(script: str \| None=None, *, path: str \| os.PathLike[str] \| None=None) -> Awaitable[None]` | Runs a script (or the file at `path`) in every document the page and its frames load from now on, before the document's own. |
| `block(resource_types: Sequence[str]=('image', 'font', 'media'), urls: Sequence[str]=()) -> Awaitable[None]` | Fails, before they leave Chrome, requests of the resource types given and those whose URLs match one of the globs in `urls`. |
| `check(selector: str, timeout: float \| None=None) -> Awaitable[None]` |  |
| `clear_permissions() -> Awaitable[None]` | Takes back every permission granted in the page's context. |
| `click(selector: str, timeout: float \| None=None) -> Awaitable[None]` |  |
| `close() -> Awaitable[None]` |  |
| `closed` |  |
| `content() -> Awaitable[str]`<br>`content(max_length: int) -> Awaitable[str \| None]` | The HTML as Chrome now has it. With `max_length`, `None` when it's longer than that many characters, measured in the browser before anything crosses to Python. |
| `cookies() -> Awaitable[list[dict[str, Any]]]` | The cookies of the page's context, as dicts. |
| `dblclick(selector: str, timeout: float \| None=None) -> Awaitable[None]` | Double-clicks the element (taps it twice on a phone). |
| `drag(source: str, target: str, timeout: float \| None=None) -> Awaitable[None]` | Drags the element `source` onto `target` with the mouse: anything that follows the mouse, or an HTML5 drag and drop. |
| `emulate_media(*, media: Literal['screen', 'print', 'null'] \| None=None, color_scheme: Literal['light', 'dark', 'no-preference', 'null'] \| None=None, reduced_motion: Literal['reduce', 'no-preference', 'null'] \| None=None, forced_colors: Literal['active', 'none', 'null'] \| None=None, contrast: Literal['more', 'no-preference', 'null'] \| None=None) -> Awaitable[None]` | The CSS media type ("screen", "print") and what prefers-color-scheme ("light", "dark", "no-preference"), prefers-reduced-motion ("reduce", "no-preference"), forced-colors ("active", "none") and prefers-contrast ("more", "no-preference") match, as Playwright's emulate_media takes them: one left out stays as it is, and "null" takes its emulation away. |
| `evaluate(js: str) -> Awaitable[Any]` | Runs `js` in the page: an expression, or a function, which is called. Resolves to the result as Python values. |
| `expect_download(pattern: str \| re.Pattern[str] \| Callable[[BrowserDownload], Any] \| None=None, timeout: float \| None=None) -> Expectation` |  |
| `expect_popup(timeout: float \| None=None) -> Expectation` | `wait_for_popup` as an async context manager: `async with page.expect_popup() as info:`, then `await info.value`. |
| `expect_request(pattern: str \| re.Pattern[str] \| Callable[[BrowserRequest], Any], timeout: float \| None=None) -> Expectation` |  |
| `expect_response(pattern: str \| re.Pattern[str] \| Callable[[BrowserResponse], Any], timeout: float \| None=None) -> Expectation` | `wait_for_response` as an async context manager, so the wait starts before what makes the request: `async with page.expect_response(p) as info:`, then `await info.value`. |
| `fill(selector: str, text: str, timeout: float \| None=None) -> Awaitable[None]` |  |
| `frame(name: str \| None=None, url: str \| re.Pattern[str] \| None=None) -> Awaitable[BrowserFrame \| None]` | The first frame with this `name`, and whose URL matches `url` (a glob or a compiled regex); None if there's none. |
| `frames() -> Awaitable[list[BrowserFrame]]` | Every frame of the page, its own first. Resolves to BrowserFrames. |
| `go_back(wait: str='load', timeout: float \| None=None) -> Awaitable[BrowserResponse \| None]` | Goes back one entry in the history and waits for `wait`. Resolves to the BrowserResponse of the document showing then, or None when there's nothing to go back to. |
| `go_forward(wait: str='load', timeout: float \| None=None) -> Awaitable[BrowserResponse \| None]` | Goes forward one entry in the history, as `go_back` goes back. |
| `goto(url: str, wait: str='load', timeout: float \| None=None) -> Awaitable[BrowserResponse]` | Navigates and waits for "domcontentloaded", "load" or "networkidle". Resolves to a BrowserResponse. |
| `grant_permissions(permissions: list[str], origin: str \| None=None) -> Awaitable[None]` | Grants permissions in the page's context, for `origin` or for every origin. |
| `hover(selector: str, timeout: float \| None=None) -> Awaitable[None]` |  |
| `on_dialog(callback: Callable[[BrowserDialog], Any]) -> None` | Calls `callback` (a function or a coroutine function) with each dialog the page opens, a BrowserDialog. One the listeners leave unanswered is dismissed once they return (`beforeunload` is accepted); without listeners, every dialog is. |
| `on_download(callback: Callable[[BrowserDownload], Any]) -> None` | Calls `callback` with each download the page starts, a BrowserDownload. |
| `on_popup(callback: Callable[[BrowserPage], Any]) -> None` | Calls `callback` with each page this one opens (a popup or a new tab), a BrowserPage, once it's running with this page's routes. |
| `on_request(callback: Callable[[BrowserRequest], Any]) -> None` | Calls `callback` with each request the page makes. |
| `on_response(callback: Callable[[BrowserResponse], Any]) -> None` | Calls `callback` (a function or a coroutine function) with each response the page gets. |
| `parse() -> Awaitable[Node]` | The page as it is now, parsed into a Netweir `Node`. |
| `pdf(path: str \| os.PathLike[str] \| None=None, *, landscape: bool=False, print_background: bool=False, scale: float \| None=None, format: str \| None=None, width: float \| None=None, height: float \| None=None, margin: float \| None=None, page_ranges: str \| None=None) -> Awaitable[bytes]` | The page as PDF bytes, also written to `path` if given. Lengths are in inches. |
| `press(key: str) -> Awaitable[None]` | Presses a key in whatever has focus: a character, or a name such as "Enter", "Tab" or "ArrowDown", after any of the modifiers "Shift", "Control", "Alt", "Meta" and "ControlOrMeta" (Meta on a Mac), joined by "+": "ControlOrMeta+A", "Shift+Tab". |
| `reload(wait: str='load', timeout: float \| None=None) -> Awaitable[BrowserResponse]` | Loads the document again and waits for `wait`. Resolves to its BrowserResponse. |
| `remove_dialog_listener(callback: Callable[[BrowserDialog], Any]) -> None` |  |
| `remove_download_listener(callback: Callable[[BrowserDownload], Any]) -> None` |  |
| `remove_popup_listener(callback: Callable[[BrowserPage], Any]) -> None` |  |
| `remove_request_listener(callback: Callable[[BrowserRequest], Any]) -> None` |  |
| `remove_response_listener(callback: Callable[[BrowserResponse], Any]) -> None` |  |
| `route(pattern: str \| re.Pattern[str] \| Callable[[str], Any], handler: Callable[[Route], Any]) -> Awaitable[None]` | Each request whose URL matches `pattern` (a glob, a compiled regex, or a callable taking the URL) goes to `handler`, called with a Route to decide about. |
| `route_from_har(path: str \| os.PathLike[str], *, url: str \| re.Pattern[str] \| Callable[[str], Any]='**/*', not_found: Literal['abort', 'fallback']='abort') -> Awaitable[None]` | Answers requests from the HAR file at `path`, with nothing sent to the network. A request it doesn't hold fails, or with `not_found="fallback"` goes on as usual. |
| `screenshot(path: str \| os.PathLike[str] \| None=None, full_page: bool=False, quality: int \| None=None) -> Awaitable[bytes]` | PNG bytes, or with a `quality` (1 to 100) JPEG ones, also written to `path` if given. |
| `scroll(selector: str \| None=None, *, x: float=0.0, y: float \| None=None, times: int \| None=None, idle: float=2.0, timeout: float \| None=None) -> Awaitable[int]` | Scrolls with the mouse wheel. Resolves to how many times more of the page loaded, when scrolling to the bottom; otherwise 0. |
| `select_option(selector: str, value: str \| Sequence[str] \| None=None, *, label: str \| Sequence[str] \| None=None, index: int \| Sequence[int] \| None=None, timeout: float \| None=None) -> Awaitable[list[str]]` | Chooses options of a <select>. Resolves to the values selected. |
| `set_cookies(cookies: list[dict[str, Any]]) -> Awaitable[None]` |  |
| `set_extra_http_headers(headers: dict[str, str]) -> Awaitable[None]` | Headers the page, its frames and its workers send with every request, after Chrome's own, in place of those it had. |
| `set_geolocation(geolocation: Geolocation \| None) -> Awaitable[None]` | Where the page is, as {"latitude", "longitude", "accuracy"}; None for Chrome's own idea, which is nowhere. The page's origin needs the "geolocation" permission too. |
| `set_input_files(selector: str, files: str \| os.PathLike[str] \| Sequence[str \| os.PathLike[str]], timeout: float \| None=None) -> Awaitable[None]` |  |
| `set_offline(offline: bool) -> Awaitable[None]` | Takes the page off the network, or back on. |
| `set_viewport_size(viewport: Size) -> Awaitable[None]` | Resizes the window so the viewport is {"width", "height"}. |
| `storage_state(path: str \| os.PathLike[str] \| None=None) -> Awaitable[dict[str, Any]]` | The page's context's cookies and the localStorage of the origins its documents came from, as a dict in Playwright's storage state form; with `path`, also written there, readable by its owner alone. |
| `title() -> Awaitable[str]` |  |
| `type(selector: str, text: str, delay: float \| tuple[float, float] \| None=None, timeout: float \| None=None) -> Awaitable[None]` | Types `text` a key at a time; see `Frame::type_text`. |
| `uncheck(selector: str, timeout: float \| None=None) -> Awaitable[None]` |  |
| `unroute(pattern: str \| re.Pattern[str] \| Callable[[str], Any], handler: Callable[[Route], Any] \| None=None) -> Awaitable[None]` | Removes the routes with `pattern` (only the one with `handler`, if given). |
| `url` | The current URL. |
| `viewport_size` | The viewport as {"width", "height"}, if Netweir sized the window. |
| `wait_for(selector: str, state: str='visible', timeout: float \| None=None) -> Awaitable[None]` |  |
| `wait_for_download(pattern: str \| re.Pattern[str] \| Callable[[BrowserDownload], Any] \| None=None, timeout: float \| None=None) -> Awaitable[BrowserDownload]` | Waits for a download whose URL matches `pattern` (a glob, a compiled regex, or a callable taking the download); any download without one. |
| `wait_for_load(wait: str='load', timeout: float \| None=None) -> Awaitable[BrowserResponse]` | Waits for the document showing now, or one that replaced it, to reach `wait`: for a popup just opened, the one it was opened for. Resolves to the BrowserResponse of the document showing then. |
| `wait_for_navigation(wait: str='load', timeout: float \| None=None) -> Awaitable[BrowserResponse]` | Waits for a navigation away from the document showing now to reach `wait`. Resolves to the BrowserResponse of the new document. |
| `wait_for_popup(timeout: float \| None=None) -> Awaitable[BrowserPage]` | Waits for the next page this one opens. |
| `wait_for_request(pattern: str \| re.Pattern[str] \| Callable[[BrowserRequest], Any], timeout: float \| None=None) -> Awaitable[BrowserRequest]` |  |
| `wait_for_response(pattern: str \| re.Pattern[str] \| Callable[[BrowserResponse], Any], timeout: float \| None=None) -> Awaitable[BrowserResponse]` | Waits for a response whose URL matches `pattern` (a glob or a compiled regex), or for which `pattern` (a callable) is true. |

## `netweir.BrowserFrame`

```python
class BrowserFrame:
    def __init__(): ...
```

A frame of a page: its own document, or one in an <iframe>, from the
page's site or another. Selectors find elements in its document.

| Member | What it does |
|---|---|
| `check(selector: str, timeout: float \| None=None) -> Awaitable[None]` |  |
| `click(selector: str, timeout: float \| None=None) -> Awaitable[None]` |  |
| `content() -> Awaitable[str]`<br>`content(max_length: int) -> Awaitable[str \| None]` |  |
| `dblclick(selector: str, timeout: float \| None=None) -> Awaitable[None]` | Double-clicks the element (taps it twice on a phone). |
| `drag(source: str, target: str, timeout: float \| None=None) -> Awaitable[None]` |  |
| `evaluate(js: str) -> Awaitable[Any]` |  |
| `fill(selector: str, text: str, timeout: float \| None=None) -> Awaitable[None]` |  |
| `hover(selector: str, timeout: float \| None=None) -> Awaitable[None]` |  |
| `name` | Its name attribute; "" for the page's own frame. |
| `parse() -> Awaitable[Node]` |  |
| `scroll(selector: str \| None=None, *, x: float=0.0, y: float \| None=None, times: int \| None=None, idle: float=2.0, timeout: float \| None=None) -> Awaitable[int]` |  |
| `select_option(selector: str, value: str \| Sequence[str] \| None=None, *, label: str \| Sequence[str] \| None=None, index: int \| Sequence[int] \| None=None, timeout: float \| None=None) -> Awaitable[list[str]]` |  |
| `set_input_files(selector: str, files: str \| os.PathLike[str] \| Sequence[str \| os.PathLike[str]], timeout: float \| None=None) -> Awaitable[None]` |  |
| `title() -> Awaitable[str]` |  |
| `type(selector: str, text: str, delay: float \| tuple[float, float] \| None=None, timeout: float \| None=None) -> Awaitable[None]` |  |
| `uncheck(selector: str, timeout: float \| None=None) -> Awaitable[None]` |  |
| `url` | Its URL when it was found. |
| `wait_for(selector: str, state: str='visible', timeout: float \| None=None) -> Awaitable[None]` |  |

## `netweir.BrowserRequest`

```python
class BrowserRequest:
    def __init__(): ...
```

A request the page made.

| Member | What it does |
|---|---|
| `headers` |  |
| `method` |  |
| `post_data` | The body sent with it, as bytes; None when there was none. |
| `resource_type` | "document", "xhr", "fetch", "image" and so on. |
| `url` |  |

## `netweir.BrowserResponse`

```python
class BrowserResponse:
    def __init__(): ...
```

A response the page got: the main document's to a navigation, or any
other the page's listeners heard about.

| Member | What it does |
|---|---|
| `body() -> Awaitable[bytes]` | The body as bytes, once it has all arrived. |
| `headers` |  |
| `json() -> Awaitable[Any]` | The body parsed as JSON. |
| `method` | The request's method. |
| `resource_type` | "document", "xhr", "fetch", "image" and so on. |
| `status` | 0 when there was no HTTP response (about:, data:). |
| `text() -> Awaitable[str]` | The body as text, read as UTF-8. |
| `url` |  |

## `netweir.BrowserDialog`

```python
class BrowserDialog:
    def __init__(): ...
```

A dialog the page is waiting on: an alert, a confirm, a prompt or a
beforeunload. Answer it once, with `accept()` or `dismiss()`; the
answer reaches the page once a person could have given it.

| Member | What it does |
|---|---|
| `accept(prompt_text: str \| None=None) -> Awaitable[None]` | Presses OK, with `prompt_text` in a prompt's box (its default if None); for beforeunload, leaves the page. It counts as answered at once, so a plain listener can call it without awaiting. |
| `default_value` | The text a prompt offers; empty for the others. |
| `dismiss() -> Awaitable[None]` | Presses Cancel; for beforeunload, stays on the page. |
| `handled` | Whether it's been answered. |
| `message` |  |
| `type` | "alert", "confirm", "prompt" or "beforeunload". |
| `url` | The URL of the frame that opened it. |

## `netweir.BrowserDownload`

```python
class BrowserDownload:
    def __init__(): ...
```

A file the page downloads, into a folder of its context's own that
goes when the context closes.

| Member | What it does |
|---|---|
| `body(timeout: float \| None=None) -> Awaitable[bytes]` | Waits for it to finish, as `path` does, and resolves to the file's bytes. |
| `cancel() -> Awaitable[None]` | Stops it, if it hasn't finished. |
| `failure(timeout: float \| None=None) -> Awaitable[str \| None]` | Waits for it to end, and resolves to None if it finished, or why it didn't ("canceled", for one cancelled or whose connection broke). Raises BrowserTimeout as `path` does. |
| `path(timeout: float \| None=None) -> Awaitable[Path]` | Waits for it to finish, and resolves to the path of the file. Raises BrowserError if it didn't finish, and BrowserTimeout if it hasn't after `timeout` seconds (the browser's if None), leaving it going. |
| `save_as(path: str \| os.PathLike[str], timeout: float \| None=None) -> Awaitable[None]` | Waits for it to finish, as `path` does, and copies the file to `path`. |
| `suggested_filename` | The name the server or the page gave the file. |
| `url` |  |

## `netweir.devices`

The phones, tablets and screens `new_page(device=...)` and `new_context(device=...)` accept, by name, with the viewport, scale and user agent each sets.

## `netweir.BrowserError`

Chrome couldn't be started, closed under a page, or a script in the
page threw.

A subclass of `Exception`.

## `netweir.BrowserTimeout`

A navigation or an action ran out of time. The message says what
never happened, such as the element never becoming visible.

From scrolling to the bottom, ``rounds`` is how many rounds of more had
loaded when the time ran out; they're still in the page. Otherwise it's
None.

A subclass of `BrowserError`, `TimeoutError`.
