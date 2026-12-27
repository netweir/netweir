# Tutorial: scrape a page that needs JavaScript

About 15 minutes. You'll meet a page whose content isn't in the HTML,
find the data hiding in it anyway, and then scrape the same page in a
real browser, so you know which to reach for.

**You need:** Python 3.11 or later, and `pip install netweir`. For the
browser half, `netweir install chrome` as well. The site is
[quotes.toscrape.com/js](https://quotes.toscrape.com/js/), a practice
site whose quotes are drawn by a script.

## The empty page

Fetch it and look for the quotes:

```python
import netweir

page = netweir.get("https://quotes.toscrape.com/js/")
print(len(page.css("div.quote")))
```

```
0
```

Nothing. A browser shows ten quotes, but they aren't in the HTML the
server sends: a script writes them in after the page loads, and a plain
fetch doesn't run scripts. That's most of what "needs JavaScript" means.

Before you start a browser, though, ask where the script got the quotes.
Open the page's source (not the inspector, which shows the page after the
scripts ran) and you'll find them sitting in the page:

```html
<script>
    var data = [
    {
        "tags": ["change", "deep-thoughts", "thinking", "world"],
        "author": {"name": "Albert Einstein", ...},
        "text": "“The world as we have created it is a process of our thinking...”"
    },
```

The data came down with the HTML. Only the drawing happens in the browser.

## Read the data, skip the browser

`page.js_data("data")` reads the value a script assigns to `data`, even
where it isn't strict JSON (unquoted keys, single quotes, trailing commas):

```python
# quotes_data.py
import netweir


class Quotes(netweir.Spider):
    start_urls = ["https://quotes.toscrape.com/js/"]

    async def parse(self, page):
        for quote in page.js_data("data"):
            yield {"text": quote["text"], "author": quote["author"]["name"]}
        if next_page := page.css("li.next a::attr(href)").get():
            yield page.follow(next_page)
```

```shell
netweir crawl quotes_data.py -o quotes.jsonl
```

That's 100 quotes over 10 pages. The Next link is ordinary HTML, so
following it works as on any page. No browser started, and each page
costs what a plain fetch costs.

## Or render it in Chrome

Some pages don't make it that easy: the data arrives from an API after
the page loads, or it's built up by code you'd rather not untangle. Then
let a real browser run the scripts. `browser=True` on a request sends it
through Chrome, and the page your callback gets is the one Chrome drew:

```python
# quotes_browser.py
import netweir


class Quotes(netweir.Spider):
    async def start(self):
        yield netweir.Request("https://quotes.toscrape.com/js/", browser=True)

    async def parse(self, page):
        for quote in page.css("div.quote"):
            yield {
                "text": quote.css("span.text::text").get(),
                "author": quote.css("small.author::text").get(),
            }
        if next_page := page.css("li.next a::attr(href)").get():
            yield page.follow(next_page, browser=True)
```

```shell
netweir crawl quotes_browser.py -o quotes.jsonl
```

The same 100 quotes, read with ordinary selectors, because by the time
your callback runs, the script has drawn them. Only the requests that ask
for it go through Chrome; a spider can mix the two freely.

## Which one?

Try them in this order:

1. **Is it in the HTML after all?** Try your selector in `netweir shell URL`
   ([Trying a page](shell.md)); it says in a second.
2. **Is it in a script on the page?** View the source and search for a
   piece of text you can see. If it's there, `page.js_data()` reads it.
3. **Does the page fetch it?** The browser's Network tab shows the
   requests a page makes. A JSON API you can call yourself is the fastest
   of all: `page.jmespath()` reads the reply.
4. **Otherwise, a browser.** `browser=True` always works, and it's the
   slowest: a whole browser drawing each page.

## Where next

- [Reading what a page says](reading.md#data-in-scripts) covers `js_data()` and
  [JMESPath](selecting.md#json) for JSON.
- [Browser](browser.md) covers clicking, typing, scrolling an endless
  feed, and waiting for what you need.
- [Steps](steps.md) writes the clicks and waits a request does in a
  browser as data, so a spider stays declarative.
