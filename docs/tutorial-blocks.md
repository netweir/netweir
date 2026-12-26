# Tutorial: get past a block

About 15 minutes. You'll run a small shop that turns scrapers away the way
Cloudflare does, watch a crawl get blocked, and then let a real browser
pass the challenge once so the rest of the crawl carries on without it.

**You need:** Python 3.11 or later, `pip install netweir`, and
`netweir install chrome`. Everything runs on your own machine: no real
site is involved.

## A shop that says no

Save this as `guarded.py`. It answers every page with a 403 and a short
script, the way a Cloudflare challenge does, until the visitor has the
cookie that script sets:

```python
# guarded.py
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

CHALLENGE = b"""<title>Just a moment...</title><script>
setTimeout(() => { document.cookie = "passed=1; path=/"; location.reload() }, 500)
</script>"""


class Shop(BaseHTTPRequestHandler):
    def do_GET(self):
        if "passed=1" not in self.headers.get("Cookie", ""):
            self.send_response(403)
            self.send_header("cf-mitigated", "challenge")
            body = CHALLENGE
        elif self.path == "/":
            self.send_response(200)
            links = "".join(f'<li><a href="/item/{n}">Item {n}</a></li>' for n in range(1, 11))
            body = f"<h1>Shop</h1><ul>{links}</ul>".encode()
        else:
            self.send_response(200)
            body = f"<h1>Item {self.path.rsplit('/', 1)[-1]}</h1>".encode()
        self.send_header("Content-Type", "text/html")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)


if __name__ == "__main__":
    ThreadingHTTPServer(("127.0.0.1", 8000), Shop).serve_forever()
```

```shell
python guarded.py
```

Leave it running, and open another terminal.

## What a block looks like

```python
import netweir

try:
    netweir.get("http://127.0.0.1:8000/")
except netweir.Blocked as e:
    print(e.vendor, e.kind)
```

```
cloudflare challenge
```

Netweir read the `cf-mitigated` header and knew the page for what it
was: not the shop, but Cloudflare asking the visitor to prove itself.
It raises rather than hand you a challenge page to parse as if it were
content. To look at the page anyway, ask for it:

```python
page = netweir.get("http://127.0.0.1:8000/", raise_on_block=False)
print(page.status, page.outcome, page.blocked)
```

```
403 blocked cloudflare
```

## A crawl that gets nowhere

Here's a spider for the shop: the front page, then each item.

```python
# shop.py
import netweir


class Shop(netweir.Spider):
    start_urls = ["http://127.0.0.1:8000/"]

    async def parse(self, page):
        for href in page.css("li a::attr(href)").getall():
            yield page.follow(href, callback=self.parse_item)

    async def parse_item(self, page):
        yield {"name": page.css("h1::text").get(), "url": page.url}
```

```shell
netweir crawl shop.py -o items.jsonl
```

```
WARNING http://127.0.0.1:8000/: blocked by cloudflare (challenge); giving up
INFO crawl finished in 14.0s: fetched 0, ... retries 3, blocked 4, sessions_replaced 3, ... items 0, ...
```

Netweir didn't give up at once. Each block got a fresh session (an
empty cookie jar, and your next proxy if you'd given it some) and
another try after a growing wait. But a script-set cookie is exactly
what an HTTP client can't earn: nothing here runs the script.

## Let a browser pass, once

```shell
netweir crawl shop.py -o items.jsonl -s browser=on_block
```

```
INFO crawl finished in ...: fetched 11, ... blocked 4, ... browser_fetches 1, browser_unblocked 1, ... items 10, ...
```

Ten items. With `browser="on_block"`, a request still blocked after its
retries is loaded once in Chrome, which runs the challenge script, waits
for the reload, and hands your callback the shop's front page. The
cookie Chrome earned then goes to the site's HTTP session, so the ten
item pages come over plain HTTP, at HTTP's speed. One browser page for
the whole crawl: that's what `browser_fetches 1` says.

Set it on the spider instead of the command line to make it the
default:

```python
class Shop(netweir.Spider):
    start_urls = ["http://127.0.0.1:8000/"]
    settings = netweir.Settings(browser="on_block")
```

## When it's still blocked

A real site can be harder than this one: a captcha a browser can't
answer alone, or a block on your IP address rather than your client.
Then a request that's blocked after everything goes to your spider's
`on_block(request, page)`, which logs it by default. And a site that
keeps blocking gets paused by the circuit breaker rather than hammered.

What helps then is usually a proxy, or a slower crawl, rather than more
force.

## Where next

- [Self-healing: blocks](self-healing.md#blocks) covers the whole ladder
  a blocked request climbs, and every number the stats count.
- [Self-healing: proxies](self-healing.md#proxies) covers rotating
  proxies and what happens when one stops working.
- [Not looking automated](browser.md#not-looking-automated) covers what
  Chrome and Firefox do to pass as a person's browser.
