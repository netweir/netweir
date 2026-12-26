# Tutorial: scrape behind a login

About 15 minutes. You'll log in to a site through its form, read what only
a logged-in visitor sees, save the login so the next run skips the form,
and then do the same inside a spider.

**You need:** Python 3.11 or later, and `pip install netweir`. The site is
[quotes.toscrape.com](https://quotes.toscrape.com/), a sandbox made for
practising scrapers: its login takes any username and password, and once
you're in, every quote gains a link to its author's Goodreads page.

## Why a login is more than a POST

Open the login page's source and you'll find a hidden field beside the two
you can see:

```html
<input type="hidden" name="csrf_token" value="KgMWwYCkrSyZOUtn..."/>
```

The server set a cookie when it sent that page, and it only takes the form
back with the token that belongs to that cookie. Post a username and
password on their own and you're turned away. So the steps are: fetch the
form, keep the cookie, send the form back with its hidden fields, keep the
cookie that comes back. A `Client` does the cookie half, and `page.form()`
does the field half.

## Log in and read the page

```python
# goodreads.py
import asyncio

import netweir

SITE = "https://quotes.toscrape.com/"


async def main():
    async with netweir.Client() as client:
        login = await client.get(SITE + "login")
        form = login.form(data={"username": "ada", "password": "anything"})
        page = await client.submit(form)
        assert page.css("a[href='/logout']"), "the login didn't take"

        links = []
        while True:
            links += page.css("a[href*='goodreads.com']::attr(href)").getall()
            next_page = page.css("li.next a::attr(href)").get()
            if not next_page:
                break
            page = await client.get(page.urljoin(next_page))

        client.storage_state("state.json")
        print(len(links), "Goodreads links")


asyncio.run(main())
```

```shell
python goodreads.py
```

```
100 Goodreads links
```

`login.form()` read every field the browser would send, the CSRF token
included, and `data=` filled in the two you care about. `client.submit()`
posted it with the session cookie and followed the redirect back to the
first page, logged in. The `assert` is there because a failed login rarely
raises: you just get the logged-out page, and scrape it without noticing.
Checking for something only a logged-in page has (here, the Logout link)
turns that into an error you'll see.

Fetch the first page without logging in and there's no Goodreads link on
it at all: they're only there for a logged-in visitor.

## Start logged in next time

The last line saved the session to `state.json`. Load it and the client
starts with the cookies, no form:

```python
# later.py
import asyncio

import netweir

SITE = "https://quotes.toscrape.com/"


async def main():
    async with netweir.Client(storage_state="state.json") as client:
        page = await client.get(SITE)
        print("logged in" if page.css("a[href='/logout']") else "logged out")


asyncio.run(main())
```

```
logged in
```

Treat `state.json` like a password: anyone with the file is logged in as
you. On Linux and macOS Netweir writes it readable by you alone (on Windows
it takes its folder's permissions), and it doesn't belong in git.
The file is in Playwright's storage-state format, so a login saved by
Playwright loads here, and the other way round.

## The same, in a spider

A spider logs in the same way: its first page is the login form, and
`Request.from_form()` sends it back. The crawl keeps cookies for you, so
every request after the login is logged in.

```python
# quotes.py
import netweir


class Quotes(netweir.Spider):
    start_urls = ["https://quotes.toscrape.com/login"]

    async def parse(self, page):
        yield netweir.Request.from_form(
            page,
            data={"username": "ada", "password": "anything"},
            callback=self.parse_quotes,
        )

    async def parse_quotes(self, page):
        for quote in page.css("div.quote"):
            yield {
                "author": quote.css("small.author::text").get(),
                "goodreads": quote.css("a[href*='goodreads.com']::attr(href)").get(),
            }
        if next_page := page.css("li.next a::attr(href)").get():
            yield page.follow(next_page, callback=self.parse_quotes)
```

```shell
netweir crawl quotes.py -o quotes.jsonl
```

That's 100 quotes, each with its author's Goodreads link. A `goodreads` of
`null` on every line means the login didn't take.

## Where next

- [Forms, logins and APIs](forms.md) covers picking a form, the submit
  button pressed, file uploads, and JSON APIs.
- [Sessions and cookies](sessions.md) covers the cookie jar, several
  logged-in users in one crawl, and starting a crawl from a saved login.
- A real site's password belongs in an environment variable or a secrets
  store, not in the spider. Read it with `os.environ["SITE_PASSWORD"]`.
