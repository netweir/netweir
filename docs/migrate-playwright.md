# Moving from Playwright

If you scrape with Playwright, Netweir's browser will feel familiar: the
methods have the same names (`goto`, `click`, `fill`, `evaluate`,
`route`, `storage_state` and the rest), and saved logins load in both.
What changes is around the edges. Netweir reads the page with selectors
instead of locators, runs a Chrome tuned not to look automated, and, more
often than you'd expect, lets you skip the browser altogether.

## One script, both ways

Here's a Playwright script that reads every quote from a site whose
quotes are drawn by JavaScript:

```python
# quotes_playwright.py
import asyncio
from urllib.parse import urljoin

from playwright.async_api import async_playwright


async def main():
    async with async_playwright() as p:
        browser = await p.chromium.launch()
        page = await browser.new_page()
        await page.goto("https://quotes.toscrape.com/js/")
        quotes = []
        while True:
            await page.wait_for_selector("div.quote")
            for quote in await page.locator("div.quote").all():
                quotes.append(
                    {
                        "text": await quote.locator("span.text").inner_text(),
                        "author": await quote.locator("small.author").inner_text(),
                    }
                )
            next_link = page.locator("li.next a")
            if not await next_link.count():
                break
            await page.goto(urljoin(page.url, await next_link.get_attribute("href")))
        await browser.close()
    print(len(quotes), "quotes")


asyncio.run(main())
```

And the same in Netweir:

```python
# quotes_netweir.py
import asyncio
from urllib.parse import urljoin

import netweir


async def main():
    async with netweir.browser() as browser:
        page = await browser.new_page()
        await page.goto("https://quotes.toscrape.com/js/")
        quotes = []
        while True:
            await page.wait_for("div.quote")
            root = await page.parse()
            for quote in root.css("div.quote"):
                quotes.append(
                    {
                        "text": quote.css("span.text::text").get(),
                        "author": quote.css("small.author::text").get(),
                    }
                )
            href = root.css("li.next a::attr(href)").get()
            if not href:
                break
            await page.goto(urljoin(page.url, href))
    print(len(quotes), "quotes")


asyncio.run(main())
```

```
100 quotes
```

Three things moved:

- **`netweir.browser()` replaces `async_playwright()` and `launch()`**,
  and closes Chrome when the block ends. `netweir install chrome` fetches
  the Chrome it's tuned for, as `playwright install` does.
- **`wait_for` replaces `wait_for_selector`**, with the same states
  (`"attached"`, `"visible"`, `"hidden"`, `"detached"`).
- **Reading goes through `page.parse()`**, which takes the rendered page
  once and gives you a Netweir node: CSS, XPath, `::text`, `::attr()`,
  `.get()` and `.getall()`, as in parsel and Scrapy. There are no locator
  objects, and no `await` per field. Actions (`click`, `fill` and the
  rest) take the selector as a string, CSS or `xpath=`, `text=` and
  `role=` as in Playwright, and wait for the element as Playwright's do.

## Do you need the browser?

Before porting the whole script, look at the page's source. This site
ships its quotes in a `<script>` as `var data = [...]` and only draws them
in the browser, so a plain fetch reads them, much faster:

```python
page = netweir.get("https://quotes.toscrape.com/js/")
quotes = page.js_data("data")
```

[Tutorial: scrape a page that needs JavaScript](tutorial-javascript.md)
walks through finding out, and what to do when the data arrives from an
API instead. And in a crawl, `netweir.Request(url, browser=True)` sends
only the pages that need it through Chrome, while the rest go over HTTP.

## What maps to what

| Playwright | Netweir |
|---|---|
| `async_playwright()`, `p.chromium.launch()` | `netweir.browser()` |
| `p.firefox.launch()` | `netweir.browser(engine="firefox")` |
| `p.webkit.launch()` | not supported: Chrome and Firefox only |
| `browser.new_context(...)`, `browser.new_page(...)` | the same, with the same options (`locale`, `timezone_id`, `viewport`, `device`, `storage_state`, ...) |
| `page.goto`, `reload`, `go_back`, `go_forward` | the same |
| `page.wait_for_selector(sel, state=...)` | `page.wait_for(sel, state=...)` |
| `page.locator(sel).inner_text()` | `(await page.parse()).css(sel + "::text").get()` |
| `page.locator(sel).all()` | `(await page.parse()).css(sel)` |
| `locator.get_attribute(name)` | `node.css(sel + "::attr(name)").get()` |
| `page.content()`, `page.title()` | the same |
| `click`, `dblclick`, `fill`, `type`, `press`, `hover`, `check`, `uncheck`, `select_option`, `set_input_files` | the same names, on the page, with the selector first |
| `page.evaluate(js)` | the same |
| `page.screenshot`, `page.pdf` | the same |
| `page.route`, `context.route`, `route_from_har` | the same |
| `page.expect_response`, `expect_request`, `expect_download`, `expect_popup` | the same |
| `page.on("dialog", ...)`, `page.on("response", ...)` | `page.on_dialog(...)`, `page.on_response(...)` |
| `context.storage_state(path=...)` | `context.storage_state(path)`: the same file format, so either loads the other's |
| `context.add_init_script` | the same |
| `expect(locator).to_have_text(...)`, the test runner, codegen | not in Netweir, which is for scraping, not testing |

[Browser](browser.md) covers each of these, and the
[API reference](api-browser.md) lists every method with its arguments.

## What you get for moving

- **A Chrome that doesn't look automated.** `navigator.webdriver` is
  false, headless Chrome sends its normal user agent rather than
  `HeadlessChrome`, and clicks and keys are real input events.
  [Not looking automated](browser.md#not-looking-automated) lists the
  rest.
- **A browser only where it's needed.** A spider sends some requests
  through Chrome and the rest over Netweir's HTTP client, which looks
  like the same Chrome on the wire, and `browser="on_block"` loads a
  page in Chrome only when the HTTP client was blocked: see
  [Self-healing: blocks](self-healing.md#blocks).
- **A crawler around it.** Queues, retries, robots.txt, checkpoints and
  output files, from [Crawling](crawling.md), with the browser as one
  way to fetch a page.
