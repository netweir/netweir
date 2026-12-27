# Forms, frames, dialogs and downloads

Pages that make you work for their content: endless feeds to scroll, forms to fill, frames to reach into, and the dialogs, popups and downloads a click can set off. Everything here is on the page `netweir.browser()` gives you; [Browser](browser.md) covers starting it.

## Scrolling, forms and frames

### Endless feeds

A feed that loads more as you scroll is the commonest reason to reach for
a browser at all. Most feeds fetch their items as JSON, so you can skip
the HTML and read that:

```python
page = await browser.new_page()
await page.goto("https://example.com/feed")

posts = []
while True:
    async with page.expect_response("**/api/posts?*") as info:
        loaded = await page.scroll(times=1)
    if not loaded:
        break  # the feed has run out
    posts += (await (await info.value).json())["posts"]
```

`scroll()` turns the mouse wheel, as a person would, down to where the
bottom of the page was, then waits up to `idle` seconds (2 by default) for
the page to grow. With `times=1` it does that once and returns 1 if more
loaded, or 0 if nothing did. Each batch the page fetched is the response
`expect_response` caught on the way.

If you only want the page with everything loaded, `await page.scroll()`
goes round until nothing more comes and returns how many times something
did; then read it with `page.parse()`. A feed that never ends never stops
growing, so give it `times=` to stop after that many rounds.

How long it may take:

- With `times=`, that's the limit, and it isn't cut short by the
  browser's `timeout`. Each step still has its own bound, so nothing
  hangs: each wait for more lasts at most `idle`, and every request to
  Chrome the browser's `timeout`.
- With `timeout=`, that's a limit on the whole call, whatever `times`
  says.
- With neither, the browser's `timeout` (30 seconds unless you changed
  it) is the limit on the whole call, so a feed still growing after that
  raises `netweir.BrowserTimeout`. Its `rounds` is how many rounds had
  loaded, and everything that loaded is still in the page, so you can
  catch it and read on, or read a long feed in rounds with `times=1` as
  above.

If the API is slow, raise `idle`; if the page swaps a "Load more" button
in instead, click it.

The wheel turns a notch (100 pixels) at a time, the way a mouse wheel
sends it, so a long way down is a long run of small turns. Boxes and
frames that scroll by themselves take the wheel before the page does, so
each turn goes where nothing like that is under the mouse, out to the
edges of the window if need be. One that fills the whole window and won't
pass its scroll on to the page stops the scroll there, as it would stop
your own mouse wheel.

`scroll()` does three other things too:

| Call | Does |
|---|---|
| `scroll("#reviews")` | wheels the element into view |
| `scroll(y=600)`, `scroll(x=-200)` | turns the wheel over the middle of the page, by that many pixels (negative is up or left) |
| `scroll("#feed", y=600)` | turns the wheel over the element, which scrolls it if it scrolls by itself |

Scrolling to the bottom moves the page as a whole. A feed that lives in a
box of its own (the page itself doesn't scroll) needs
`scroll("#feed", y=...)` in a loop instead.

### Forms

Here's a whole order form: a dropdown, a list where you can pick several,
a checkbox and a file.

```python
await page.goto("https://example.com/order")
await page.select_option("#size", "m")
await page.select_option("#extras", ["milk", "lemon"])
await page.select_option("#country", label="United Kingdom")
await page.check("#gift-wrap")
await page.set_input_files("#receipt", "receipt.pdf")
await page.click("button[type=submit]")
```

`select_option(selector, value)` picks the option with that `value`
attribute; `label=` picks by the text shown, and `index=` by position
from 0. Each takes one or a list, and a list needs a `<select multiple>`.
It returns the values selected. The page hears `input` and then `change`,
as when a person picks something, and hears nothing if the option was
already the one selected. It waits for the `<select>` to be visible and
enabled and for the option to be there, so options a script adds later
are fine; if the option never turns up, `netweir.BrowserTimeout` says
which one.

`check(selector)` and `uncheck(selector)` click a checkbox or radio
button only if it isn't already the way you want, then make sure the
click worked. You can point them at a `<label>` instead, which is handy
when a page hides the real checkbox behind a styled one. A radio button
can't be unchecked by clicking it, so `uncheck` on one raises
`netweir.BrowserError`; check another in its group.

`set_input_files(selector, files)` takes a path or a list of paths, and a
list needs `<input type=file multiple>`. A missing file raises
`FileNotFoundError` before anything is sent. An empty list clears the
input. With `connect`, the paths are read on the machine Chrome runs on.

`hover(selector)` moves the mouse over the element, for menus and
tooltips that only appear on `:hover` or `mouseover`.

### Dragging

`drag(source, target)` presses the mouse on the middle of `source`, moves
it a step at a time to the middle of `target` and lets go:

```python
await page.drag("#card-7", "#column-done")
```

That works for both kinds of drag a page can have. Sliders, sortable
lists and map panning follow the mouse itself, and see `mousedown`, a
run of `mousemove` and `mouseup`. An element with `draggable=true` makes
an HTML5 drag and drop instead, and the page sees `dragstart`,
`dragenter`, `dragover`, `drop` and `dragend`, with whatever the page put
in `dataTransfer` there to read on the drop. `source` must be visible,
still and not covered, as for a click; `target` must be visible and
still. Both have to show in the window at once, since a held mouse can't
scroll the page: if they don't, `drag` raises `ValueError` before
pressing anything, and you can scroll or make the window bigger. If a
drag fails partway, it's called off and the button let go, so the page
isn't left mid-drag. A phone's page has no mouse, so `drag` raises
`ValueError` there too.

### Frames

Selectors only look inside the document they run in, so an element in an
`<iframe>` can't be reached from the page. Get the frame and act on that:

```python
frame = await page.frame(name="checkout")
await frame.fill("#card-name", "Ada Lovelace")
await frame.click("button.pay")

for frame in await page.frames():
    print(frame.name, frame.url)
```

`page.frames()` lists every frame, the page's own first. `page.frame()`
finds the first with that `name`, a `url` matching a glob or compiled
regex, or both, and gives `None` if there isn't one. A frame has the
methods a page uses to read and act: `content`, `parse`, `title`,
`evaluate`, `click`, `fill`, `hover`, `drag`, `scroll`, `select_option`,
`check`, `uncheck`, `set_input_files` and `wait_for`. Keys go wherever focus is,
so after `frame.fill(...)`, `page.press("Enter")` presses Enter in the
frame. Frames from other sites, which Chrome runs in processes of their
own, work the same way.

A frame's `name` and `url` are what they were when you asked for it.
Once the frame loads a different page, from this site or another (a
payment or sign-in frame often does), its actions work on the new one;
once the frame is removed they raise `netweir.BrowserError`.

A frame's requests count as the page's, whichever site it's from.
`on_request`, `on_response` and the `wait_for_`/`expect_` methods hear
them, `block()` and `route()` apply to them, and a response's `body()`
works the same. That includes a route you add after the frame has
loaded. So if a payment frame from another site fetches its JSON, you
can still wait for it:

```python
async with page.expect_response("**/api/quote*") as info:
    await frame.click("#refresh")
quote = await (await info.value).json()
```

## Dialogs, popups and downloads

### Dialogs

An `alert()`, `confirm()` or `prompt()` stops the page until someone
answers it, and so does the "leave this site?" question a page can ask
before it unloads. Netweir answers every one, so a page never waits for
nobody. Alerts, confirms and prompts are dismissed, as pressing Escape
would. A page asking before it unloads is left: your own `goto()` is
what asked to leave.

To answer them yourself, add a listener:

```python
async def answer(dialog):
    if dialog.type == "prompt":
        await dialog.accept("Ada")
    else:
        await dialog.dismiss()

page.on_dialog(answer)
```

A dialog has `type` (`"alert"`, `"confirm"`, `"prompt"` or
`"beforeunload"`), `message`, `default_value` (the text a prompt offers)
and `url`, the frame that opened it. `accept(prompt_text=None)` presses
OK, with `prompt_text` in a prompt's box; `dismiss()` presses Cancel.
A listener can be an `async` function, or a plain one, which can call
`accept()` or `dismiss()` without awaiting it. One that returns without
answering, or raises, leaves the dialog to the default, and answering
twice raises `netweir.BrowserError`. Dialogs opened by frames, other
sites' included, come to the page's listeners.
`page.remove_dialog_listener(answer)` goes back to the defaults.

A dialog's listeners run one at a time on the event loop that added the
first of them, and a page's dialogs are meant for one loop at a time, as
its other listeners are.

Whoever answers, the answer reaches the page between half a second and
a second and a half after the dialog opened, picked at random each time.
A page can time how long `confirm()` kept it waiting, and nobody answers
in a millisecond. So each dialog costs you about a second. To change
that, launch with `netweir.browser(dialog_pause=(least, most))` in
seconds; the same pause comes before using a tab brought back to the
front (see below). Shorter is faster, and easier for a page to spot.

`close()` never waits on a page's question about leaving: it closes the
page without asking.

### Popups and new tabs

A link with `target=_blank`, or a script that calls `window.open()` when
you click, opens a new page. Catch it the way you catch a response:

```python
async with page.expect_popup() as info:
    await page.click("a.details")
popup = await info.value
await popup.wait_for_load()
details = await popup.parse()
```

`await page.wait_for_popup()` waits from when it's called, and
`page.on_popup(callback)` hears every one. A popup is a `BrowserPage`
like any other. It reaches you once it's running, before its document
has loaded, which is what `await popup.wait_for_load()` waits for; it
returns that document's response. `wait_for_load()` takes `wait=` and
`timeout=` as `goto()` does, and works on any page: it waits for the
document showing now, or one that replaced it.

What you set up on the opener reaches the popup from its first request.
Its `route()` and `block()` apply there, behind any routes the popup
gets of its own, and so do its context's; the popup shares its
opener's cookies, and looks no more automated than any other page.
Listeners don't carry over: add them to the popup. Closing a page from
`browser.new_page()` closes its popups too.

A new tab opens in front, and Chrome counts the tab it was opened from
as hidden, as in a window you're looking at. When you act on the opener
again (`click`, `fill`, `press`, `hover`, `drag`, `scroll`, `check`,
`select_option`, `set_input_files`), or wait on it (`wait_for`,
`wait_for_navigation`, `wait_for_load`), Netweir brings its tab back to
the front first, and pauses a moment, as you would.

Firefox puts every page in a window of its own, so every page is showing,
but only one window has the focus at a time. Acting on a page gives it
the focus first, with the same pause. Waiting on one doesn't need the
focus, only a page that's showing, so pages you wait on side by side
don't take turns at it, and don't pause.

Reading it doesn't: `evaluate`, `content`, `parse`, `title` and
`screenshot` work on a tab behind and leave it there, so reading a
popup and its opener in turn doesn't flip between them. A tab behind
gets no animation frames and slow timers, though, so a script you
`evaluate` there that waits on the page's next frame
(`requestAnimationFrame`) won't finish until the tab is in front again.

Chrome blocks a popup that isn't opened from a click, for Netweir as for
anyone, so `page.evaluate("window.open('/x')")` opens nothing. Click
whatever opens it.

### Downloads

A link to a file, or a response sent as an attachment, downloads
instead of showing:

```python
async with page.expect_download("**/*.csv") as info:
    await page.click("a.export")
download = await info.value
await download.save_as("prices.csv")
```

A download has `url` and `suggested_filename`, the name the site gave
it. `await download.save_as(path)` copies the file once it has all
arrived, `await download.body()` gives its bytes, and
`await download.path()` gives the file itself. They wait for the
download to finish, and raise `netweir.BrowserError` if it didn't.
`await download.failure()` waits too, and gives `None`, or `"canceled"`:
that's what Chrome reports for a download that was cancelled and for one
whose connection broke. `await download.cancel()` stops one.

Like every other wait, none of them waits longer than the browser's
`timeout`. A big file on a slow line can need more, so each takes
`timeout=` in seconds: `save_as(path, timeout=600)`, say. Running out
raises `netweir.BrowserTimeout` and leaves the download going, so cancel
it if you've given up on it.
`wait_for_download` and `expect_download` take a pattern as
`wait_for_response` does, or none for the next download, and
`on_download(callback)` hears each one, frames' downloads included,
other sites' too.

Each context saves its downloads in a temporary folder of its own,
removed when the context closes. A page from `browser.new_page()` has a
context of its own, so its downloads go when the page closes: save what
you want to keep. Nothing lands in your Downloads folder. On Windows, a
download still under way when its context closes can keep its folder
there until the browser closes, since Windows won't delete a file Chrome
has open.

Nobody listening, nothing downloads. A download that reaches no
`on_download`, `wait_for_download` or `expect_download` is cancelled as
it starts, so a link to a 4 GB file can't fill your disk behind your
back, and so is one you let go of before it finishes. Keep hold of the
download (or of `save_as()` running on it) for as long as you want it.

`goto()` to a file raises `netweir.FetchError` with `net::ERR_ABORTED`,
since no page came back. With a download listener, the download happens
all the same, and `on_download` hears it.

With `connect=`, the folder is on the machine running Netweir, so a
Chrome running somewhere else (in Docker, say) can't save there.
