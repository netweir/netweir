# Items: pipelines, files and exporters

What happens to an item after your callback yields it: pipelines that clean, check or drop it, the files and images it names, and the exporters that write it out.

## Pipelines

Every item passes through the spider's pipelines, in order:

```python
def in_stock(item):
    return item if item["stock"] > 0 else None   # None drops it


async def with_currency(item):
    return {**item, "currency": "GBP"}


class Books(netweir.Spider):
    pipelines = [in_stock, with_currency, netweir.export.jsonl("books.jsonl")]
```

A stage is any function, sync or async, that returns the item, a changed
item, or `None` to drop it. An exception in a callback or a pipeline is
logged with the page's URL and counted, and the crawl carries on; set
`fail_fast=True` to stop at the first one.

A stage can also be an object with a `process_item(item, spider)` method,
which is how Scrapy writes pipelines, so one from a Scrapy project works
as it is. An object stage may have `open_spider(spider)`, called before
the first request, and `close_spider(spider)`, called once the crawl has
ended, however it ended:

```python
import sqlite3


class Database:
    def open_spider(self, spider):
        self.db = sqlite3.connect("books.db")

    def process_item(self, item, spider):
        self.db.execute("insert into books values (?, ?)", (item["title"], item["price"]))
        return item

    def close_spider(self, spider):
        self.db.commit()
        self.db.close()
```

Raising `netweir.DropItem` (or a subclass) in a stage drops the item, as
returning `None` does; Scrapy's `DropItem` works too. Any of these can be async. If
`open_spider` raises, the crawl stops before
it fetches anything, so a database that's down is found out at once, not
a thousand pages in.

## Downloading files and images

Sometimes the text isn't the whole job: you want the PDF datasheet each
product page links to, or the cover of every book. List the URLs on the
item and add a stage that fetches them:

```python
import netweir


class Books(netweir.Spider):
    start_urls = ["https://books.toscrape.com/"]
    pipelines = [
        netweir.images("covers/", thumbs={"small": (50, 50)}),
        netweir.export.jsonl("books.jsonl"),
    ]

    def parse(self, page):
        for book in page.css("article.product_pod"):
            yield {
                "title": book.css("h3 a::attr(title)").get(),
                "image_urls": [page.urljoin(book.css("img::attr(src)").get())],
            }
```

Each book then comes out with a note of what was stored for it:

```
{"title": "A Light in the Attic",
 "image_urls": ["https://books.toscrape.com/media/cache/2c/da/2cda...e8b.jpg"],
 "images": [{"url": "https://books.toscrape.com/media/cache/2c/da/2cda...e8b.jpg",
             "path": "full/5f1c0a6a...9d1e.jpg",
             "checksum": "b9d2e6...c41a",
             "status": "downloaded"}]}
```

`netweir.files(store)` does the same for any kind of file, reading
`file_urls` and writing `files`. Those are Scrapy's field names, so items
built for Scrapy's FilesPipeline and ImagesPipeline work as they are;
`urls_field=` and `result_field=` pick others.

Where things go:

- `store` is a directory, or a URL such as `s3://bucket/books` that fsspec
  can write to (install the same packages as for [cloud
  storage](#cloud-storage)). Each file is uploaded the moment it's
  stored, not at the end of the crawl.
- A file is stored at `full/<SHA1 of its URL>.<extension>`. The
  extension comes from the URL if it's one Netweir knows (pdf, jpg, png,
  webp, avif, zip, docx and four dozen like them; not php or asp),
  otherwise from the Content-Type, otherwise there's none. The list is
  Netweir's own, so a URL gets the same name on every Python and every
  machine. Images are always `full/<SHA1>.jpg`, with each thumbnail at
  `thumbs/<name>/<SHA1>.jpg`.
- That's Scrapy's layout, and for most files Scrapy's names too. They
  differ where Scrapy would write the URL differently before hashing it
  (Scrapy percent-encodes it first, so a URL with spaces or non-ASCII
  characters hashes differently), and where the extension would differ:
  Scrapy never takes one from the Content-Type, and asks Python's
  mimetypes, so `.jpeg` there is `.jpg`.
- `checksum` is the MD5 of what was stored, as in Scrapy. For a file
  that's `"uptodate"` in a local store, the file is read to work it out.
  In a cloud store it isn't downloaded again just for that: the checksum
  is what the bucket records (S3's ETag for a file uploaded in one piece,
  Google Cloud Storage's MD5), and `None` where it records nothing
  usable. An S3 object encrypted with SSE-KMS has an ETag that isn't its
  MD5, so the checksum is wrong there, as it is in Scrapy.

`status` says how the file got there. `"downloaded"` means it was
fetched; `"cached"` that it came from the crawl's [cache](recrawling.md#caching-while-you-develop);
`"uptodate"` that the store already had it, written less than `expires`
ago, so nothing was fetched. `expires` is 90 days unless you say
otherwise, in seconds or as a `timedelta`; `None` keeps a file for good.
For a store in the cloud, Netweir asks fsspec when the file was written;
S3, Google Cloud Storage and fsspec's own memory store say, and where a
filesystem doesn't, the file is fetched every run.

The same URL in a thousand items is fetched once a crawl. A download that
fails (a 404, a timeout, robots.txt saying no, a bucket that refuses the
upload) is logged and left out of the item's list, and the item carries
on to the next stage, as in Scrapy. Later items naming the same URL get
the same answer without another try.
The crawl's stats count them: `files_downloaded`, `files_cached`,
`files_uptodate` and `files_failed`, plus `images_too_small` for
`netweir.images`.

### The downloads are the crawl's own

Files aren't fetched by a separate client on the side. They go through
the same engine as the pages, so everything that keeps the crawl polite
and unblocked applies to them too: robots.txt and TDMRep, each site's
delay and `per_domain`, the session's cookies, the proxies and their
rotation, retries, the cache, the WARC and HAR files, and
`max_response_size`. A file is fetched in the cookie jar of the request
whose page gave the item (its `meta["cookiejar"]`, or the crawl's own),
so a file behind a login comes with the login. A URL is still fetched
once a crawl, in the jar of the first item to name it, and stored at
`full/<SHA-1 of the URL>.<ext>`, as Scrapy stores it. With
`netweir.files(store, per_jar=True)` (or `netweir.images`), each named
jar fetches its own copy and keeps it at `full/<SHA-1>.<ext>` of the
jar's name as the crawl names it (`meta["cookiejar"]` as JSON, so
`"ada"` with its quotes), a NUL character and the URL; the crawl's own
jar keeps the URL's SHA-1. A file goes out as a page's own script would ask for
it, and an image as an `<img>` on the page would, with the page as the
Referer:

```
Sec-Fetch-Dest: image
Sec-Fetch-Mode: no-cors
Accept: image/avif,image/webp,image/apng,image/svg+xml,image/*,*/*;q=0.8
```

What a download isn't is a page. It doesn't count toward `max_pages` or
`max_pages_per_domain`, isn't held to `allowed_domains` (covers often
live on another domain, a CDN), isn't parsed, followed or handed to a
callback, isn't remembered by deltafetch, and never goes to Chrome. It
also goes ahead of the site's waiting pages, since an item is waiting
for it.

That last part matters, because the crawl waits too. While an item's
files download, the engine keeps fetching pages, but your callbacks and
pipelines don't run again until that item's files are stored. One
item's files download at the same time, as many as `per_domain` allows.
A slow file holds the crawl for as long as it takes, retries included,
and `max_time` isn't looked at meanwhile. So is a file on a site that
keeps blocking: the [circuit breaker](settings.md) pauses that
site, `breaker_pause` (five minutes by default), and the file waits it
out.

### Images

`netweir.images` needs Pillow:

```
pip install "netweir[images]"
```

Every image is stored as an RGB JPEG; a transparent one is laid over
white first. `thumbs` names the thumbnails you want and the box each one
fits in, keeping the image's shape, and a thumbnail is never bigger than
the image. `min_size=(width, height)` skips anything smaller, says so in
the log and counts it in `images_too_small`:

```python
netweir.images("s3://my-bucket/covers", thumbs={"small": (50, 50), "big": (270, 270)}, min_size=(100, 100))
```

Converting and resizing happen on a thread, not in the crawl's event
loop, two images at a time. An image's pixels take far more memory than
its file: a 64 MB PNG can need several hundred MB to decode. So an image
with more than `max_pixels` pixels (25 million by default, a 5000 × 5000
picture) fails without being decoded; raise it if you need bigger. Pillow
refuses anything above about 179 million pixels itself, so a `max_pixels`
above that changes nothing. An animated GIF or WebP is judged, converted
and stored by its first frame.

### Checkpoints, workers and shared queues

A download is never saved in a [checkpoint](self-healing.md#checkpoints).
If a crawl stops while an item's files are downloading, that item hadn't
been written yet, so the resumed crawl fetches its page again, and the
files with it; whatever was already stored comes back as `"uptodate"`. A
file only appears under its final name once it's complete, so a crawl cut
off part way never leaves half a file behind.

With `workers`, pipelines run in the main process, downloads included,
and nothing changes. With a [shared queue](distributed.md), each process
downloads the files of the items it handles and only skips repeats it
has seen itself. Point every process at the same bucket and a file one
of them stored is `"uptodate"` for the rest; give each a local directory
and each machine keeps its own copies.

## Exporters

`run(output=...)`, `-o` and the exporters write items in Rust:

| | File | Notes |
|---|---|---|
| `netweir.export.jsonl(path)` | `.jsonl`, `.jl` | one JSON object per line, keys in the item's order |
| `netweir.export.json(path)` | `.json` | one JSON array, an item a line, as Scrapy writes it |
| `netweir.export.xml(path, root="items", item="item")` | `.xml` | Scrapy's layout: an `<item>` per item inside `<items>` |
| `netweir.export.csv(path, fields=None)` | `.csv` | columns are `fields`, or the first item's keys; others are left out with one warning |
| `netweir.export.parquet(path)` | `.parquet` | column types from the first 1,000 items; values that don't fit are stored as null, with a warning |

A spreadsheet runs a CSV cell that starts with `=`, `+`, `-` or `@` as a
formula, and values go into the file as the page had them: open a CSV of
pages you don't trust as text, or clean those cells first.

Dates become ISO 8601 strings, `Decimal`s and integers too big for 64 bits
become strings, and NaN becomes null. Each run writes the file afresh,
except a run that [resumes from a checkpoint](self-healing.md#checkpoints),
which adds to it, a JSON or XML file included: the new items go after the
last one and the file stays valid.

In XML, a dict's keys become elements and a list's values become `<value>`
elements, as in Scrapy, and `None` is an empty element. Booleans are
written `true` and `false`. A key that isn't a valid element name has
each character a name can't hold replaced with `_`, and `_` put in front
if it starts with a digit: `"unit price"` is written `<unit_price>`. The
names keep to the stricter, older XML rules, so every XML parser reads
the file.
Characters XML can't hold at all, such as most control characters, are
left out.

### Cloud storage

Give any exporter, or `-o`, a URL such as `s3://bucket/books.jsonl` or
`gs://bucket/books.parquet`, and the file goes there. It's written on
your disk as the crawl goes and uploaded once it's finished, through
[fsspec](https://filesystem-spec.readthedocs.io/), which you install with
the package for your storage:

```
pip install fsspec s3fs     # Amazon S3
pip install fsspec gcsfs    # Google Cloud Storage
```

Credentials come from where those packages look for them, such as
`AWS_PROFILE` or `GOOGLE_APPLICATION_CREDENTIALS`. A missing package or a
scheme fsspec doesn't know is an error when the exporter is made, before
the crawl starts. If the upload fails, the error names the local file,
which is kept. A crawl with a checkpoint can't write to cloud storage,
since resuming adds to the output file; nor can one sharing a
[queue](distributed.md#your-items), since a process killed before the
upload would lose items the queue has as done. Write to a local file and
upload it when the crawl is done.

### Batches

`batch=N` starts a new file every `N` items. Put `{batch}` (1, 2, 3 ...)
in the path to name each one, and if you like `{time}` too, for the time
the batch began, in UTC (`2026-10-12T03-04-05Z`). Any other braces in the
path are written twice, `{{` and `}}`:

```python
class Books(netweir.Spider):
    pipelines = [netweir.export.jsonl("books-{batch}.jsonl", batch=1000)]
```

```
netweir crawl books.py -o "books-{batch}.jsonl" --batch 1000
```

Each batch is finished, and uploaded if it goes to cloud storage, as soon
as it's full, so the files appear while the crawl runs. A crawl with no
items still writes the first batch, empty. Each run numbers its batches
from 1 again, so files a longer earlier run left with higher numbers stay
beside the new ones; add `{time}`, or clear the folder first, to keep
runs apart. Batches can't be combined with a checkpoint.

### Field names

Every exporter takes `field_names="zyte"`, which writes keys in camelCase
at every depth (`regular_price` becomes `regularPrice`), as the common
item schema Zyte's API uses writes them. Items from
[auto-extraction](extraction.md) then match items from that API column
for column:

```python
class Shop(netweir.Spider):
    pipelines = [netweir.export.jsonl("products.jsonl", field_names="zyte")]
```
