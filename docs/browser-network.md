# A page's requests: watching, blocking and tracing

Everything a page fetches goes past you first. Read what it loaded (often the JSON behind what you're scraping), block or change requests before they leave, replay a HAR file, and trace what Chrome did.

## Tracing

When a page is slow and you can't tell why, record what Chrome did while it
loaded:

```python
await browser.start_tracing(screenshots=True)
await page.goto("https://example.com/")
await browser.stop_tracing("trace.json")
```

Open `trace.json` in the Performance panel of Chrome's developer tools, or at
[ui.perfetto.dev](https://ui.perfetto.dev). `stop_tracing` returns the bytes
too, and without a path that's all it does.

A trace covers the whole browser, every page in it, and a browser records one
at a time: starting a second raises an error, as does stopping when none has
started. `categories=`
takes Chrome's trace categories in place of the ones the Performance panel
records. Tracing slows Chrome down and a trace can run to many megabytes, so
it's for looking into a problem, not for leaving on in a crawl. It holds the
URLs the pages visited, and with `screenshots=True` what they showed, so treat
the file as you would the pages themselves.

## Reading what the page fetched

Plenty of pages that need JavaScript are a thin shell around an API. The
list you're after arrives as JSON, and the page's script turns it into
HTML. You can skip the HTML and take the JSON:

```python
page = await browser.new_page()
await page.goto("https://example.com/catalogue")
async with page.expect_response("**/api/products*") as info:
    await page.click("button.load-more")
response = await info.value
products = (await response.json())["products"]
```

`expect_response` starts waiting when the `async with` block starts, so
the response can't arrive before you're listening, however fast the
server is. `await info.value` is the first response that matched. If you
just want to wait, `await page.wait_for_response(pattern)` does the same
from the moment it's called.

A pattern is one of three things:

- A glob, matched against the whole URL: `*` is anything but a `/`, `**`
  is anything at all, `{png,jpg}` is either, and every other character,
  `?` included, is itself. So `"**/api/*"` matches
  `https://example.com/api/items?page=2`, and `"**/*.{png,jpg}"` matches
  every PNG and JPEG.
- A compiled regex, searched for in the URL: `re.compile(r"/api/v\d+/")`.
- A function that takes the response and returns true for the one you
  want: `lambda r: r.resource_type == "xhr" and r.status == 200`. It can be
  `async`; a slow one holds nothing else up, but among `async` functions
  the first to say yes wins, which may not be the earliest response.

A response has `url`, `status`, `headers`, `method` (the request's) and
`resource_type`: `"document"`, `"xhr"`, `"fetch"`, `"image"`,
`"stylesheet"`, `"script"`, `"font"`, `"media"` and so on. Its body is
fetched only when you ask: `await response.body()` for bytes,
`await response.text()` for text read as UTF-8, `await response.json()`
for the parsed JSON. They wait for the body to finish arriving. The
response `goto` returns works the same way.

Chrome keeps bodies only for the page that's showing. Once the page moves
on to another document, the bodies from the old one are gone, and asking
for one raises `netweir.BrowserError` saying so. Read what you need
before you navigate. A body Chrome couldn't decode, such as a broken
image, comes back empty.

To see everything rather than wait for one response, add a listener:

```python
def seen(response):
    print(response.status, response.resource_type, response.url)

page.on_response(seen)
await page.goto("https://example.com/")
page.remove_response_listener(seen)
```

A listener can be a plain function or an `async` one, and an exception in
it is logged to the `netweir` logger rather than raised. `on_request`,
`wait_for_request` and `expect_request` do the same for requests as they
go out; a request has `url`, `method`, `headers`, `resource_type` and
`post_data` (the body it sends, as bytes, or `None`).

Nothing piles up behind your back. Netweir only hears Chrome's network
events while a listener or a wait wants them, and keeps none of them:
a response nobody asked for is let go as it arrives.

`wait_for_response` and `expect_response` take `timeout=` in seconds, the
browser's `timeout` by default, and raise `netweir.BrowserTimeout` when
it runs out. If the page closes first, they raise `netweir.BrowserError`.

Use a page's listeners, waits and routes from one event loop at a time.
A page can outlive its loop (two `asyncio.run` calls, or a test framework
that gives each test a loop of its own). When the loop that reads the
page's events or routes ends, every listener and route on the page is
dropped, whichever loop added it, and the page carries on without them:
its requests go on unchanged. Add what you need again in the new loop.
A listener or wait added from another thread's loop does run on that
loop, but its routes would still be served by the first.

## Blocking and changing requests

The quickest win is not fetching what you'll never look at. Images, fonts
and video are most of a page's weight:

```python
page = await browser.new_page()
await page.block()  # images, fonts and media
await page.block(resource_types=(), urls=["**/analytics/**", "**/*.mp4"])
await page.goto("https://example.com/")
```

`block()` takes `resource_types` (`("image", "font", "media")` unless you
say otherwise) and `urls`, a list of globs. Each call adds to what the
page already blocks. A blocked request fails inside Chrome before it's
sent, so the server never sees it, and the page sees a network error as
it would for any failed request. Before a request is sent, Chrome can't
tell `fetch()` from `XMLHttpRequest`, so blocking `"xhr"` or `"fetch"`
blocks both.

For more than yes or no, add a route. Every request whose URL matches
the pattern goes to your handler, which decides what happens to it:

```python
async def handle(route):
    if route.request.resource_type == "xhr":
        await route.fulfill(json={"items": ["a test item"]})
    else:
        headers = dict(route.request.headers) | {"X-Debug": "1"}
        await route.continue_(headers=headers)

await page.route("**/api/**", handle)
```

The handler gets a `Route`, with the request as `route.request`, and calls
one of:

| Method | Does |
|---|---|
| `abort()` | fails the request; the page sees a network error |
| `continue_(url=None, method=None, headers=None, body=None)` | sends it on, changed as asked; `headers` replace all of the request's headers, so start from `route.request.headers` to change one |
| `fulfill(status=200, headers=None, body=None, json=None)` | answers it without it leaving Chrome; `body` is bytes or a str, and `json` is sent as JSON with an `application/json` content type |

Patterns work as they do for waiting, except that a function gets the
URL rather than a response. Routes are asked in turn, so a slow `async`
pattern function holds up the page's other routed requests. When more
than one route matches, the newest wins. `await page.unroute(pattern)` removes the routes with that pattern
(only the one with that handler, if you pass it as well).

### Replaying a HAR file

A HAR file holds what a page fetched and what came back. Replay one and the
page gets those answers with nothing sent to the network, so you can run a
scraper against a site's recorded pages as often as you like, offline, and
get the same result each time:

```python
await page.route_from_har("shop.har")
await page.goto("https://shop.example/")
```

Save the file from Chrome's or Firefox's network panel, or use the one a
[crawl's `har` setting](recrawling.md#keeping-what-you-fetched) writes. A
request is matched on its method and URL, and on its body when the same URL
was asked different things. Requests alike get the answers in the order they
were recorded, and then the last one again.

A request the file doesn't hold fails, as if the network were down, so nothing
leaks out by accident. Pass `not_found="fallback"` to let those go to the
network instead, and `url=` (a pattern, as for `route`) to replay only part of
a site. `route_from_har` is a route like any other: a newer route wins over it,
and it works on a context too.

A context has `route` and `unroute` too, and they apply to every page in
it, the ones open now and the ones you open later. A page's own routes
come first; if none of them matches, the context's get the request.

Requests are never left hanging. A handler that returns without deciding,
or raises (the exception goes to the `netweir` logger), lets the request
go on unchanged. One that hasn't decided by the browser's `timeout` (30
seconds unless you changed it) loses the request, which goes on unchanged
too; deciding after that raises `netweir.BrowserError`.

Routing has a cost: while a page has routes, every request it makes is
held in Chrome until Netweir has asked your Python code about it, which is
a round trip each. `block()` with resource types only holds requests of
those types, and decides them without asking Python.

A page can ask Chrome to fetch pages before anyone follows a link to
them, with speculation rules (`<script type="speculationrules">`) or
`<link rel=prerender>`. Chrome would do that fetching itself, where no
route sees it, so every Chrome Netweir starts has preloading turned off,
as you can turn it off in Chrome's settings; it fetches none of them, and
a page can't tell. Following such a link is then an ordinary navigation
that your routes see. `<link rel=prefetch>` is the page's own request,
routed like an image.

Some things routes don't see. In a crawl, a page that robots.txt or
TDMRep rules out is refused before any route is asked, and no route can
answer for it. Nor can a route send a page elsewhere to get round them:
`continue_(url=...)` on a page the crawl checked has the new URL checked
too, and one ruled out fails with `ERR_BLOCKED_BY_CLIENT`, exactly as a
refused page does, without being fetched. Requests from frames, other
sites' included, and from the page's workers are heard and routed like
the page's own. Known limit: in a browser you `connect` to with
preloading on, or in `chrome-headless-shell`, which ignores the setting,
what a page's speculation rules ask Chrome to fetch ahead goes out
unrouted. And
if you pass `--disable-features=NoStatePrefetchHoldback`,
`<link rel=prerender>` is fetched unrouted again. What service workers and shared workers fetch for
themselves isn't: Chrome runs those for the browser, not the page. Nor
is the script of a worker started by another worker, though what that
worker fetches afterwards is. A worklet's module (`audioWorklet`,
`CSS.paintWorklet`) is routed and blocked, but listeners don't hear it. A redirect's own response
isn't reported to listeners: you hear about the response the redirects
end at.
