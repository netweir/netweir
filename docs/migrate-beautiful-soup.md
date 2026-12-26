# Moving from requests and Beautiful Soup

If you fetch with requests and read with Beautiful Soup, the code that reads
the page hardly changes: a Netweir page answers `find`, `find_all`,
`select` and `get_text` the way Beautiful Soup does. What changes is the
fetch, which now looks like a real browser, and the parse, which runs in
Rust.

## One script, both ways

With requests and Beautiful Soup:

```python
# soup_books.py
import requests
from bs4 import BeautifulSoup

html = requests.get("https://books.toscrape.com/", timeout=30).text
soup = BeautifulSoup(html, "html.parser")
books = [
    (
        article.find("h3").find("a")["title"],
        article.find("p", class_="price_color").get_text(),
    )
    for article in soup.find_all("article", class_="product_pod")
]
```

With Netweir:

```python
# netweir_books.py
import netweir

page = netweir.get("https://books.toscrape.com/")
books = [
    (
        article.find("h3").find("a")["title"],
        article.find("p", class_="price_color").get_text(),
    )
    for article in page.find_all("article", class_="product_pod")
]
```

The two lines that fetch and parse became one, and the rest is the same
code. Both give the same 20 books.

## What maps to what

| With requests and Beautiful Soup | With Netweir |
|---|---|
| `requests.get(url)` | `netweir.get(url)`, sent as Chrome sends it |
| `requests.post(url, data=..., json=...)` | `netweir.post(url, form=..., json=...)` |
| `requests.Session()` | `netweir.Client()`, which keeps cookies across requests |
| `BeautifulSoup(html, "html.parser")` | nothing: the page is already parsed |
| `soup.find`, `find_all`, `select`, `select_one` | the same, on the page or any node |
| `tag.get_text()`, `.string`, `.parent`, `.children` | the same |
| `soup.find("a")["href"]` and `urljoin` | `page.urljoin(node["href"])`, or `page.css("a::attr(href)")` |

## Two differences

Both are deliberate:

- **Attribute values are strings.** `node["class"]` is `"product_pod"` (or
  `"book sold"`), not a list. Filters such as `class_="sold"` still match
  one class out of several.
- **`get_text()` leaves out scripts and styles,** the contents of
  `<script>`, `<style>` and `<template>`, as Beautiful Soup 4.10 and later
  do.

## Past one page

A script that loops over pages with requests becomes a spider: it follows
the links, keeps to the site's pace and robots.txt, and can carry on after a
crash. [Tutorial: your first spider](tutorial-first-spider.md) walks
through one, and [Selecting](selecting.md#beautiful-soup-style) has every
Beautiful Soup method Netweir answers.
