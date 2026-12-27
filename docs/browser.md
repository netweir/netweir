# Browser

Some pages are built by JavaScript after they load, and some sites won't
show anything until a real browser has passed their checks. For those,
Netweir drives Chrome. It's an async API:

```python
import netweir

async with netweir.browser() as browser:
    page = await browser.new_page()
    response = await page.goto("https://quotes.toscrape.com/js/")
    await page.click("li.next a")
    await page.wait_for("div.quote")
    root = await page.parse()
    quotes = root.css("span.text::text").getall()
```

`page.parse()` gives a Netweir `Node`, so everything in
[Selecting](selecting.md) works on the rendered page.

This page covers starting Chrome or Firefox, moving around a page and
acting on it, JavaScript, screenshots, and using a browser in a crawl.
Two pages go further:

- [Forms, frames, dialogs and downloads](browser-interaction.md):
  endless feeds, forms, frames, and what a click can set off.
- [A page's requests: watching, blocking and tracing](browser-network.md):
  what the page fetched, blocking and changing requests, HAR files and
  traces.

## Starting Chrome

`netweir.browser()` starts the Chrome at `$NETWEIR_CHROME`, or else the
newest one `netweir install chrome` installed, or else the first of Google
Chrome, Chrome for Testing and Chromium in their usual places. An
installed one comes first even when the system's Chrome is newer, so
after updating Netweir, run `netweir install chrome` again to move up to
the version its newest profile is for.

If you don't have Chrome, or want the one Netweir is tuned for:

```
netweir install chrome
```

downloads the Chrome for Testing build whose version matches Netweir's
newest Chrome profile into `~/.netweir/chrome/` (`$NETWEIR_HOME` moves
it). Chrome for Testing is Chrome without the auto-updates, so a crawl's
cookie hand-back always has a profile that matches. It names itself
Chromium where Google Chrome adds its own name, so its pages present the
brands of the Google Chrome version Netweir has a profile for, as the HTTP
client does. `--headless-shell` installs `chrome-headless-shell` instead,
which is lighter and faster but easier to tell from a real browser; pass
its path as `executable` to use it. A crawl that obeys robots.txt or
TDMRep won't use it (see [In a crawl](#in-a-crawl)).

On Windows, the install also lets Chrome's sandbox read the folder, as
Chrome's own installer does: Chrome runs its network service and other
helpers in a sandbox that can only read folders granted to app packages,
and without that, pages fail to load with `ERR_ABORTED`. A Chrome
installed by an earlier Netweir gets the same access the first time it's
started, so there's no need to install it again. Netweir never changes
the access of a Chrome it didn't install.

On Ubuntu 23.10 and later, Chrome for Testing may not start at all:
Ubuntu stops the user namespaces its sandbox needs unless an AppArmor
profile allows them, and only the Google Chrome package installs one. If
Chrome won't start, the error ends with what Chrome said, such as "No
usable sandbox". Allowing user namespaces keeps the sandbox on:

```
sudo sysctl -w kernel.apparmor_restrict_unprivileged_userns=0
```

That lasts until the machine restarts. Passing `--no-sandbox` in `args`
also works, but leaves pages less contained than Chrome means them to be.

`$NETWEIR_CHROME_ARGS` adds switches to every Chrome Netweir starts,
separated by spaces, on top of `args`. It's for what a machine needs
whatever the code says. On a macOS virtual machine, such as a cloud Mac or
a CI runner, the virtual GPU now and then hangs on Chrome's work and macOS
stops taking any more from it; Chrome then stops answering, and Netweir's
error says it "didn't answer". Software rendering avoids the GPU:

```
export NETWEIR_CHROME_ARGS=--disable-gpu
```

A page can tell software rendering from a real GPU through WebGL, so leave
it off where the GPU works.

The options:

| Option | Default | Does |
|---|---|---|
| `executable` | `None` | the Chrome to start, instead of searching |
| `headless` | `True` | `False` opens a window |
| `args` | `()` | more Chrome command-line switches; with your own `--user-agent=`, pages say that and keep Chrome's behaviour under the flag: high-entropy client hints empty, and Chrome's own brands even where Netweir would present Google Chrome's |
| `timeout` | `30.0` | the default limit, in seconds, for navigations and actions, and for Chrome to answer anything Netweir asks it |
| `proxy` | `None` | an `http://`, `https://` or `socks5://` proxy for everything the browser fetches (Firefox takes `socks4://` too); for an HTTP(S) proxy, a username and password in it are given when it asks (neither browser can log in to a SOCKS proxy). Through a SOCKS5 proxy, the proxy looks up every name. |
| `connect` | `None` | drive a browser that's already running, instead of starting one: a `ws://` DevTools URL, or `http://host:port` |
| `user_data_dir` | `None` | a profile folder to use and keep, so cookies and storage are still there next time |

Use it with `async with`, or `await` it and call `await browser.close()`
yourself. Each browser Netweir starts gets a fresh profile, deleted when it
closes. A program that ends without closing it, even one that crashes or
is killed, still takes Chrome with it within a few seconds. Chrome is
given the time to quit properly first, so a `user_data_dir` keeps
cookies it hadn't saved yet. The temporary profile stays behind, as a
`netweir-chrome-*` folder in the temporary directory, until the next
browser Netweir starts clears it away. A browser you `connect` to is
never ended this way: Netweir didn't start it.

To stay logged in from one run to the next, give Chrome a folder of your
own:

```python
async with netweir.browser(user_data_dir="~/.cache/shop-profile") as browser:
    page = await browser.new_page()
    await page.goto("https://example.com/account")
```

Netweir creates the folder if it isn't there and never deletes it. The
cookies, local storage and cache a page keeps are saved there when the
browser closes, and the next browser started with the same folder starts
with them. With `user_data_dir`, `new_page()` opens pages in the profile
itself, so they share its cookies with each other; `new_context()` still
gives you a context that's thrown away. Only one Chrome can use a profile
at a time, so close the first before starting another with the same
folder. Cookies that only last the session (no expiry date) aren't kept.
Netweir turns off Chrome's "Preload pages" setting (Settings >
Performance) in the folder before Chrome starts, and it stays off there:
it changes that one value in the `Preferences` file of the profile Chrome
opens and leaves the rest as it was (see
[Blocking and changing requests](browser-network.md#blocking-and-changing-requests) for
why). Point `user_data_dir` at the folder you browse with every day and
that setting is off for your own browsing in that profile too; turn it
back on in Chrome's settings if you want it. A `--user-data-dir=` switch in
`args` (or `-user-data-dir=`, which Chrome reads the same) counts as
`user_data_dir`: that folder gets the same, and is kept. It's used as
given, as Chrome uses it: a relative path is relative to the working
directory, and `~` isn't expanded. A profile name, from
`--profile-directory=` or the folder's Local State, has to be one folder
inside it; anything else (`..`, a path) fails the launch.

Google Chrome won't let anything drive it with its own default profile,
the folder it opens when started with no `--user-data-dir`:
`~/Library/Application Support/Google/Chrome` on macOS,
`~/.config/google-chrome` on Linux, `%LOCALAPPDATA%\Google\Chrome\User Data`
on Windows, and the same for Beta, Dev and Canary. Chrome turns remote
control off for that folder, so a launch with it fails at once, saying
so. The way round it is a copy: close Chrome, copy the folder somewhere
else and give Netweir that. The copy keeps settings and local storage,
but Chrome encrypts cookies with a key the copy may not get, so expect
to log in once more. Or use Chrome for Testing, which
`netweir install chrome` installs and which takes any folder.
Netweir refuses the launch before it touches the folder when it can tell
that's what you've given it; when it can't, as with a Google Chrome
installed somewhere unusual, Chrome's own refusal ends the launch.

With `connect`, Netweir drives a Chrome that's already running, started
with `--remote-debugging-port`, or anything else that speaks the DevTools
protocol. Pass the `ws://` URL Chrome prints, or `http://host:port` and
Netweir asks it for the URL; Chrome only answers that when `host` is an IP
address or `localhost`, so for one in Docker, say, use the `ws://` URL.
Nothing is launched, so `executable`, `args`, `proxy` and `headless`
don't apply, and Netweir can't turn that Chrome's "Preload pages" setting
off: turn it off yourself, or pages fetched ahead go past your routes. Closing the browser, or dropping it, closes the pages
Netweir opened and leaves the browser running. A `wss://` URL works too:
its certificate is checked against Chrome's own root store (not against
certificates installed on the machine, such as a company's).

## Starting Firefox

`engine="firefox"` drives Firefox instead of Chrome:

```python
async with netweir.browser(engine="firefox") as browser:
    page = await browser.new_page()
    await page.goto("https://quotes.toscrape.com/js/")
```

It starts the Firefox at `$NETWEIR_FIREFOX`, or else the newest one
`netweir install firefox` installed:

```
netweir install firefox
```

That downloads Mozilla's Firefox 162.0.1 into `~/.netweir/firefox/`
(`$NETWEIR_HOME` moves it), checked against the SHA-256 sums Netweir
keeps for that build. The browser tests run on Firefox too, and the
table further down lists what they skip there and why.

On Linux, Mozilla ships Firefox as a `.tar.xz`, and it runs on a
desktop's libraries. A minimal server or container image has neither
`xz` nor those libraries, so install them first. On Ubuntu 24.04:

```
sudo apt install xz-utils libgtk-3-0t64 libasound2t64 libx11-xcb1 libdbus-glib-1-2
```

Firefox driven over WebDriver BiDi normally tells every page it's
automated: `navigator.webdriver` is true and no setting turns that off.
Netweir starts the Firefox it installed so that pages can't tell. CI
compares what about 45 page-visible properties say in Netweir's Firefox
and in the same build started by hand, headless and headed, on Linux,
macOS and Windows, and any difference fails the build. To get there,
Netweir adds two startup files to the Firefox it installs, so it won't
start one it didn't install that way. To drive any other Firefox, ask
for automation mode, which pages can tell:

```python
netweir.browser(engine="firefox", executable="/Applications/Firefox.app/Contents/MacOS/firefox", stealth=False)
```

`browser.engine` says which browser is running (`"chrome"` or
`"firefox"`), and `browser.stealth` is False only in automation mode.

A `user_data_dir` for Firefox must be a new folder, or one an earlier
launch made. Netweir refuses a folder holding a Firefox profile it didn't
make, `stealth=False` or not, so it never changes a person's own.
A kept profile keeps its cookies and storage in the container Netweir's
pages use, so logins from the profile's normal tabs aren't there.

A `proxy` becomes Firefox's own proxy setting, so everything Firefox
fetches goes through it, its own requests as well as the pages'. A login
in it is given the way Firefox gives one it saved, without a prompt; one
the proxy refuses fails the page with `ERR_PROXY_CONNECTION_FAILED`
instead of being tried again. Through a SOCKS5 proxy, Firefox looks up no
names itself. An `https://` proxy, which Firefox's own setting can't
name, is given to it as a one-line PAC script.

What Firefox doesn't do, which raises `BrowserError` naming the feature,
where Chrome would do it:

| Feature | On Firefox |
|---|---|
| `connect` | Netweir starts its own Firefox; it doesn't attach to one |
| `worker_header_order` | Chrome's only |
| a phone's environment, `is_mobile`, `has_touch` | Chrome's only |
| `reduced_motion`, `forced_colors`, `contrast` and a media type, in an environment or `emulate_media()` | Firefox's WebDriver BiDi overrides only `prefers-color-scheme` |
| `color_scheme="no-preference"` | Firefox's override takes only `"light"` or `"dark"` |
| permissions for every origin | Firefox's `permissions.setPermission` takes one origin: grant them to an origin instead |
| `download.cancel()` | Firefox's WebDriver BiDi has no command to stop a download |
| an HTML5 drag (`drag()` from a `draggable` element) | Firefox's WebDriver starts the drag but ends it without a `drop` |
| `start_tracing()` and `stop_tracing()` | Chrome's DevTools format |

`color_scheme` and `emulate_media(color_scheme=...)` set the same
override Firefox's DevTools do, so the media query and the colours of a
page drawn in `color-scheme: light dark` follow it, as they would the
system's. A cookie with a `partition_key` is kept under that top-level
site, as one a frame set with `Partitioned` would be, but `cookies()`
gives it back without its `partition_key`: Firefox doesn't say which
partition a cookie is in.

Keyboard shortcuts edit a field the way the system Firefox runs on does
(Command on macOS, Control elsewhere), whatever system the page's
environment says.

## Pages and contexts

`browser.new_page()` opens a page with cookies and storage of its own, so
two pages never see each other's logins. For pages that should share them,
open a context:

```python
async with await browser.new_context() as context:
    first = await context.new_page()
    second = await context.new_page()
```

Closing a context closes its pages; closing the browser closes everything.

A page or a context can be given an environment: a viewport and screen,
a phone, a language and time zone, a place, permissions and more, with
Playwright's names (`browser.new_context(locale="de-DE",
timezone_id="Europe/Berlin")`, `browser.new_page(device="Galaxy S23")`).
[A page's environment](environment.md) has all of it. A page given none
shows a 1280 by 720 viewport on a 1920 by 1080 screen.

## Navigating

`await page.goto(url, wait="load")` loads the page and waits for its
`load` event; `wait="domcontentloaded"` returns sooner, and
`wait="networkidle"` waits until nothing has been requested for half a
second. It returns a `BrowserResponse` with the `status`, final `url` and
`headers` of the document. A 404 is returned like any page; a page that
couldn't be reached at all raises `netweir.FetchError`, as `netweir.get()`
does. One failure is tried again before you see it: on Windows 11, Chrome
now and then can't get a local port for a connection and fails with
`net::ERR_NO_BUFFER_SPACE` before sending anything. `goto()` asks again,
up to twice, as a reload would, and raises only if that fails too.

`page.url` is where the page is now, `await page.title()` its title and
`await page.content()` its HTML as Chrome currently has it.
`await page.content(max_length=n)` gives `None` instead when the HTML is
longer than `n` characters. The browser measures it, in Netweir's own
world, so a page too big never crosses to Python, and the page's scripts
can't make it look shorter.

When an action loads another page, `await page.wait_for_navigation()` waits
for it and returns its response. It waits for a navigation that starts
after it's called, so start it before the click:

```python
moved = asyncio.ensure_future(page.wait_for_navigation())
await page.click("a.next")
response = await moved
```

`await page.go_back()` and `await page.go_forward()` move through the
page's history as the browser's buttons do, taking the same `wait=` and
`timeout=` as `goto()`. Each returns the response of the document it
lands on, or `None` when there's nowhere to go; a new page's history
starts at the blank page it opened on. Chrome keeps a page you left whole
for a while (its back-forward cache), and going back to it shows it again
without loading it: you get the response it first had, and its scripts
carry on where they were. An entry a script made with `history.pushState`,
or a `#fragment`, loads nothing either, so its response has that entry's
`url` and a `status` of 0. `await page.reload()` loads the page again and
returns its new response.

A page that can't be loaded again raises `netweir.FetchError`, as
`goto()` does: its server has gone, say, or it was the answer to a form
you sent, which Chrome won't send twice without asking
(`net::ERR_CACHE_MISS`). If the entry's answer is a download, or the
page you're leaving asks whether you really want to go and your dialog
listener says to stay or doesn't answer, nothing loads, and you get
`netweir.BrowserTimeout` once the time runs out.

## Acting on the page

| Method | Does |
|---|---|
| `click(selector)` | clicks the middle of the element with the mouse |
| `dblclick(selector)` | double-clicks it the same way |
| `fill(selector, text)` | replaces what's in a field with `text` in one go, as pasting would |
| `type(selector, text, delay=None)` | clicks the field and replaces what's in it by typing `text` a key at a time, each held for a person's time, Shift and all; between keys a pause within `delay` (seconds, or a `(least, most)` pair; 0.08 to 0.25 by default). See [Typing](steps.md#typing) |
| `press(key)` | presses a key: a character, or `"Enter"`, `"Tab"`, `"Escape"`, `"Backspace"`, `"Delete"`, the arrows, `"Home"`, `"End"`, `"PageUp"`, `"PageDown"`. Hold modifiers with it by naming them first, joined with `+`: `"Shift+Tab"`, `"Control+A"`, `"Meta+Shift+ArrowLeft"`. See [Keyboard shortcuts](#keyboard-shortcuts) |
| `wait_for(selector, state="visible")` | waits until the element is `"attached"`, `"visible"`, `"hidden"` or `"detached"` |
| `hover(selector)` | moves the mouse over the element |
| `drag(source, target)` | drags one element onto another with the mouse. See [Dragging](browser-interaction.md#dragging) |
| `scroll(...)`, `select_option(...)`, `check(...)`, `uncheck(...)`, `set_input_files(...)` | see [Scrolling, forms and frames](browser-interaction.md#scrolling-forms-and-frames) |

Selectors are CSS, or XPath after `xpath=` (`page.click("xpath=//button[2]")`).
When the markup is a mess of generated class names, say what the element says
instead:

```python
await page.click("text=Sign in")                  # anywhere in its text, in either case
await page.click('text="Sign in"')                # its whole text, exactly
await page.click("role=button[name=Sign in]")     # a button with that name
await page.fill('role=textbox[name="Email"]', "ada@example.com")
await page.wait_for("role=dialog")
```

`text=` finds the smallest element holding the text, and reads a button
input's value too. `role=` knows an element's role from its `role` attribute
or its tag (`<a href>` is a `link`, `<h2>` a `heading`), and its name from
`aria-label`, `aria-labelledby`, a `<label>`, `alt`, its text, `title` or
`placeholder`, which covers the common cases of the accessible name's rules
but not all of them. Either picks the first visible match, or the first if
none is visible. Like CSS, neither looks inside shadow roots or other frames;
use a [frame](browser-interaction.md#frames) for those.
You don't need to wait before acting: `click` and
`fill` keep trying until the element can take the action, up to the
timeout. A click waits for the element to exist, be visible, stop moving,
be enabled and not be covered by anything else; `fill` waits for a
visible, enabled field that isn't read-only.

If the time runs out, `netweir.BrowserTimeout` (a `TimeoutError`) says
which of those never happened, such as "something else was always at its
centre, covering it". Each method takes `timeout=` in seconds.

### Keyboard shortcuts

The modifiers are `Shift`, `Control`, `Alt` and `Meta` (Command on a
Mac), and `ControlOrMeta`, which is Meta when the page says it's on a Mac
and Control anywhere else. That's the one to use for the shortcuts that
differ, so your script works whatever system your pages say they're on:

```python
await page.click("#notes")
await page.press("ControlOrMeta+A")
await page.press("Backspace")
```

Each modifier goes down in the order you name it, a moment apart, then
the key, then they come up in reverse, so the page sees the same
`keydown` and `keyup` events, `ctrlKey`, `shiftKey` and all, that a
keyboard sends. They come up even if pressing the key fails. Shift with a
digit or symbol types what's above it on a US keyboard, so
`"Shift+1"` is `!`. Modifiers on their own, such as `"Shift"` or
`"Control+Shift"`, are pressed and let go. `"+"` on its own is the plus
key, and so is the last `+` of `"Shift++"`. Names are case-sensitive,
and a modifier or key Netweir doesn't know raises `ValueError` before
anything is pressed.

In a text field, the editing shortcuts act as they do on the system the
page says it's on: select all, deleting and moving a word at a time
(`Control` off a Mac, `Alt` on one), to the start or end of the line or
field (`Meta` and the arrows on a Mac, `Control+Home` and `Control+End`
elsewhere), and with `Shift` held a move selects as it goes. Undo is
`ControlOrMeta+Z`, and redo is that with `Shift`, or `Control+Y` off a
Mac. Copy, cut
and paste don't work in headless Chrome.

## Running JavaScript

```python
count = await page.evaluate("document.querySelectorAll('li').length")
data = await page.evaluate("() => fetch('/api/items').then(r => r.json())")
```

`evaluate` runs an expression, or a function, which it calls. A promise
is awaited, and the result comes back as Python values (dicts, lists,
strings, numbers, `True`, `False`, `None`). Values JSON can't hold come
back as text: `NaN`, `Infinity`, `-0` and BigInts as `"NaN"`,
`"Infinity"`, `"-0"` and their digits. An error thrown in the page raises
`netweir.BrowserError` with its message.

`evaluate` has no timeout of its own, so a promise that never settles
waits forever. Wrap it in `asyncio.wait_for` if that can happen.

## Screenshots, PDFs and cookies

`await page.screenshot("page.png", full_page=True)` saves a PNG and returns
its bytes; leave out the path to get only the bytes. `quality=` (1 to 100)
makes a JPEG of that quality instead, often a tenth the size.

`await page.pdf("page.pdf")` saves the page laid out as for printing and
returns the bytes; leave out the path to get only the bytes. Printing drops
background colours and images unless you pass `print_background=True`.

```python
await page.pdf(
    "report.pdf",
    format="A4",             # Letter, Legal, Tabloid, A3, A4 or A5; Letter by default
    landscape=True,
    margin=0.5,              # inches, on all four sides
    scale=0.8,
    page_ranges="1-3, 5",
)
```

`width=` and `height=`, in inches, take the place of `format=`. `landscape`
swaps the two, so give them as they'd be upright.

`await page.cookies()` returns the cookies of the page's context as dicts
with `name`, `value`, `domain`, `path`, `expires`, `http_only`, `secure`,
`same_site` and `partition_key`. `await page.set_cookies([...])` takes the
same dicts, or Playwright's (`httpOnly`, `sameSite`); `name`, `value` and
`domain` are required. A domain with a leading dot is the domain's and its
subdomains'; without one, the cookie stays that host's alone, where
Playwright's `add_cookies` would make it the domain's.

`await context.storage_state(path="state.json")` saves the context's
cookies and localStorage in Playwright's format, and
`browser.new_context(storage_state="state.json")` starts a context with
them. The same file starts a `netweir.Client` logged in. See
[Sessions and cookies](sessions.md).

## In a crawl

A spider can send some requests through Chrome and the rest through the
much faster HTTP client:

```python
class Shop(netweir.Spider):
    async def start(self):
        yield netweir.Request("https://example.com/catalogue", browser=True)

    async def parse(self, page):
        await page.browser.click("button.load-more")
        await page.browser.wait_for("li.product:nth-child(40)")
        root = await page.browser.parse()
        for href in root.css("li.product a::attr(href)").getall():
            yield page.follow(href)
```

The page a browser request gives its callback is the one Chrome rendered,
so `page.css(...)` sees what the scripts built. `page.browser` is the live
page until the callback returns, then it closes. Browser requests wait their
turn like any other: robots.txt, each site's limits and its delay all
apply. Chrome follows redirects, and a page's own scripts, by itself; each
page it's about to load in the tab is checked against that site's
robots.txt and TDMRep first, and one they rule out isn't fetched (the
request is dropped, as over HTTP). Chrome fetches no page ahead of time
for the crawl, so a page's speculation rules can't get one past the
check either. `chrome-headless-shell` would, whatever its settings say,
so a crawl with `obey_robots` or `obey_tdmrep` on refuses to start it:
its browser requests fail with an error saying so. Use Chrome
(`netweir install chrome`, without `--headless-shell`), or turn both
off if you mean to crawl without them. The check stays on while your callback
drives `page.browser`: navigating it somewhere ruled out fails with
Chrome's `ERR_BLOCKED_BY_CLIENT`. `browser_pages` (4 by default) caps how many are
open at once. `browser_block=("image", "font", "media")` has every page
the crawl opens in Chrome skip those, as `page.block()` would.
A declarative spider's rules read the rendered HTML, so callbacks the rules
call, and a rules spider's own `parse`, get the rendered page but not
`page.browser`.

For what most pages need before they're read, such as a banner to
dismiss, a button to click or a feed to scroll, a request can carry
`steps`, which Chrome does before the callback, and a rule can carry them
too. See [Steps](steps.md).

A page Chrome answers with a server error (500, 502, 503, 504, 408, 522 or
524) is tried again in Chrome, up to `retries` times, as the HTTP client
would; other error statuses go to the callback as they are.

Two settings make Chrome step in on its own:

- `browser="on_block"`: a request still blocked after its retries is
  loaded once in Chrome, which waits up to 20 seconds for a challenge to
  pass. If it gets through, the site's HTTP session takes Chrome's
  cookies, so the next requests to that site go back to the HTTP client.
  Those cookies are often tied to the browser that earned them, so the
  session switches to Netweir's profile for the installed Chrome's
  version; if Netweir has none, a warning says so. If Chrome can't be
  started, the request goes to `on_block` as before, and a warning says
  why.
- `browser="always"`: every request goes through Chrome.

`browser_engine="firefox"` has the crawl use Firefox for all of this
instead, the one `netweir install firefox` installed. Cookies it earns go
back to the HTTP client with Netweir's profile for that Firefox version,
as Chrome's do with Chrome's. `browser_engine="match"` picks the browser
the crawl's requests already look like: Firefox when `profile` is a
Firefox one, Chrome otherwise. Firefox goes through the crawl's proxy as
Chrome does.

Chrome is started the first time the crawl needs it, and again if it
dies. If it can't start, browser requests fail, each saying why, and it's
tried again a minute later.

Chrome goes through the crawl's `proxy`, login included, so the cookies it
earns come from the address the HTTP client uses. It doesn't move through
`proxies` as a blocked HTTP session does: it and the session it hands its
cookies to both use `proxy`. With `proxy_rotation="per_request"` or
`"per_host"` there's no `proxy`, so Chrome takes the next healthy one of
`proxies` when it starts and keeps it for every page; the session it hands
its cookies to goes through that one too.

The stats count `browser_fetches`, pages Chrome fetched, and
`browser_unblocked`, blocked requests it got through. Each hand-back counts
in `sessions_replaced` too. `browser_steps` and `browser_steps_failed`
count the [steps](steps.md) run on those pages, and the ones that failed.

## Not looking automated

A browser that's being driven usually shows it, and bot protection looks.
Netweir avoids these giveaways:

- `navigator.webdriver` is false.
- Headless Chrome calls itself `HeadlessChrome` in its user agent. Netweir
  sends the normal user agent instead, with the client hints Chrome
  reports for itself, in the request headers, in the page, and in its
  workers and service workers. Chrome only says what those are before
  the user agent is changed, so the first headless launch on a machine
  starts a Chrome of its own to ask. The answer is kept in
  `~/.netweir/chrome-identity.json` for the next program, and asked again
  when Chrome or the operating system is updated.
- It never turns on the DevTools domains whose side effects page scripts
  can notice, and its own scripts run where the page can't see them.
- Clicks, keys, hovering and scrolling are real input events, not
  JavaScript calls.
- A dialog is never answered sooner than a person could answer it, and
  Chrome's popup blocker stays on.
- Headless Chrome's own screen is 800 by 600, smaller than the windows it
  opens. Netweir gives it a 1920 by 1080 one, and sizes every page's real
  window, so the window always fits the screen.
- A viewport, a screen, a phone, a language or a time zone is set where
  Chrome sets it for itself, so the page, its workers and frames from
  other sites all say the same; see [A page's environment](environment.md).
- Chrome for Testing is started as Google Chrome ships: without the
  infobar that took 56 pixels from every page's window, and without the
  field trial config that showed page script one language and moved
  Accept-Language among a document's headers.
- With `netweir.browser(worker_header_order=True)`, a worker's script
  is asked for with its headers in Google Chrome's order, which DevTools'
  user agent override otherwise changes (User-Agent comes early). It's
  off by default because it slows every page; see
  [A page's environment](environment.md#what-it-cant-hide).

A test in the repository loads a page that checks the first two from page
script and the server checks the request headers; the test also fails if
any of the DevTools domains in the third was turned on.

That isn't everything a site can check. `select_option`, and clearing a
file input, change the element from a script and send the `input` and
`change` events it would send; a page that checks `event.isTrusted` can
tell those apart from a person's. In a service worker, the
high-entropy client hints (`getHighEntropyValues`) come back empty.

WebGL names the machine's real graphics card, and Netweir doesn't hide
it. A server without a GPU has no card to name, and what the page sees
instead is a well-known sign of a server. Chrome reports its software
renderer, SwiftShader, headless or not. Firefox on Linux reports
`llvmpipe, or similar` with a window (under Xvfb, with Mesa installed),
and has no WebGL at all headless. Where that matters, run on a machine
with a GPU. When Chrome's renderer is a software one, Netweir says so
once per program, as a warning (from Python, on the `netweir` logger).
