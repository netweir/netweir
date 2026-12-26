# Tutorial: your first spider

About 15 minutes. You'll write a spider that walks every page of a bookshop,
opens each book, and saves 1,000 books with their price, UPC and stock to a
file.

**You need:** Python 3.11 or later, and `pip install netweir`. The shop is
[books.toscrape.com](https://books.toscrape.com/), a site made for
practising scrapers.

## 1. Look at a page first

Before writing a spider, find the parts of the page you want. Try
selectors at a Python prompt, or in a file like this:

```python
import netweir

page = netweir.get("https://books.toscrape.com/")
print(page.css("article.product_pod h3 a::attr(title)").getall()[:2])
# ['A Light in the Attic', 'Tipping the Velvet']
print(page.css("li.next a::attr(href)").get())
# catalogue/page-2.html
```

Each book is an `article.product_pod`, its title is the link's `title`
attribute, and the "next" button points at the next page of 20.

## 2. Walk every page

A spider is a class. `start_urls` is where it begins; `parse` gets each page
and yields what it found and the links worth following:

```python
# books.py
import netweir


class Books(netweir.Spider):
    start_urls = ["https://books.toscrape.com/"]

    async def parse(self, page):
        for book in page.css("article.product_pod"):
            yield {
                "title": book.css("h3 a::attr(title)").get(),
                "price": book.css(".price_color::text").get(),
            }
        if next_page := page.css("li.next a::attr(href)").get():
            yield page.follow(next_page)
```

Run it, and the file's extension picks the format:

```shell
netweir crawl books.py -o books.jsonl
```

Netweir reads the site's robots.txt first, paces its requests to how fast the
site answers, and stops when there's no next page. Count what you got:

```shell
wc -l books.jsonl
```

```
1000 books.jsonl
```

## 3. Open each book

The listing has the title and price, but the UPC and stock are on each
book's own page. Follow the link to it, and give that page its own callback:

```python
# books.py
import netweir


class Books(netweir.Spider):
    start_urls = ["https://books.toscrape.com/"]

    async def parse(self, page):
        for link in page.css("article.product_pod h3 a::attr(href)").getall():
            yield page.follow(link, callback=self.parse_book)
        if next_page := page.css("li.next a::attr(href)").get():
            yield page.follow(next_page)

    async def parse_book(self, page):
        yield {
            "title": page.css("h1::text").get(),
            "price": page.css(".product_main .price_color::text").get(),
            "upc": page.xpath("//th[.='UPC']/following-sibling::td/text()").get(),
            "stock": int(page.css(".availability::text").re_first(r"\d+") or 0),
            "url": page.url,
        }
```

Run it again:

```shell
netweir crawl books.py -o books.jsonl
wc -l books.jsonl
```

```
1000 books.jsonl
```

Each line is now one book, read from its own page, with its UPC and how many
are in stock.

## Next

- Stop a crawl halfway and carry on later: [Tutorial: crawl with a checkpoint](tutorial-checkpoints.md).
- Every way to select: [Selecting](selecting.md).
- Spiders in depth, pipelines and exports: [Crawling](crawling.md).
