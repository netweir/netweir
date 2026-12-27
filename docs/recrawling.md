# Recrawling and archiving

A crawl you run every day shouldn't fetch everything every day. This page covers keeping responses while you develop a spider, skipping what an earlier run already got, and archiving what you fetched as WARC or HAR files.

## Caching while you develop

You'll run a spider you're writing thirty times before it's right. Without
a cache, that's thirty crawls of the same pages: thirty waits for every
polite delay, and thirty rounds of load on a site that never asked for any.
Give the crawl a directory and it keeps what it fetched:

```
netweir crawl quotes.py -s cache=.cache
```

or `settings = netweir.Settings(cache=".cache")` on the spider. Run it
again and every page it already has comes off your disk. No request goes
out, not even for robots.txt, and nothing waits. Your callback gets the
same page as before: URL, status, headers and body. A page that redirected
comes back as where it ended up, with no hops.

What's kept is what you'd want back. A block, a 401, 403 or 451, a 429, a
server error or a request that failed is never kept, so the next run asks
the site again rather than replaying the bad answer. Pages fetched in
Chrome aren't kept either: their callback gets a live page, and a stored
one can't stand in for that. Cookies a cached page set, on the way through
a redirect too, still reach the crawl's session, so a cached login keeps
you logged in.

A page is looked up by its method, URL and body, never its headers: two
POSTs with different bodies are two entries, but the same URL fetched with
two different `Accept-Language` headers is one. A page cached by a run that
ignored robots.txt or TDMRep isn't served to one that obeys them; that run
fetches it again.

Pages from the cache count in the stats as `cache_hits` (and in `fetched`,
since your callback got them, but not in `bytes`, since nothing was
downloaded), and toward `max_pages`, so a cached rerun of a 20-page crawl
still stops at 20. A checkpoint works with it as without.

A kept page stays until you clear it. Set `cache_expiry=3600` to fetch
anything older than an hour again. To start afresh, delete the directory.
Nothing is ever evicted, so the cache grows with every new page: fine for
the few hundred pages a spider in progress sees, not something to leave on
for a crawl of the whole site.

## Skipping what you already have

Say you crawl a shop's catalogue every morning. Yesterday's run wrote ten
thousand products, and today maybe forty are new. Without help, today's
run fetches all ten thousand again to find the forty. Give it somewhere to
remember what it found:

```python
class Shop(netweir.Spider):
    settings = netweir.Settings(deltafetch="state/shop")
```

or `-s deltafetch=state/shop`. Now a request whose page gave an item in an
earlier run is dropped before it's fetched, counted as `skipped_delta`.
Listing pages give links, not items, so they're never remembered: every run
reads them all and finds the forty. It's the idea behind scrapy-deltafetch,
with the differences listed below.

Your output keeps every run's items. With `deltafetch` set, each run adds to
its output file rather than starting it afresh, so `-o shop.jsonl` holds
yesterday's ten thousand and today's forty. That's what makes skipping safe:
the items of a page that's skipped are already in the file. JSON Lines, CSV
(one header, whose columns the next runs keep), JSON and XML files go on
from where the last run left them,
and a Parquet output gets a part per run beside it (`shop.1.parquet`,
`shop.2.parquet`), which pyarrow reads together as one dataset as long
as every run's items have the same fields and types (each part's columns
come from its own items). Batches
(`batch=`) go beside the last run's, numbered on from them (`shop-4.jsonl`
after `shop-3.jsonl`), and a run with nothing new writes no file at all.

If you'd rather keep each run's new items apart, move the file away when a
run is done, to an archive, say: the next run starts the file again and
writes only what's new. Or give each run a file of its own:

```
netweir crawl shop.py -s deltafetch=state/shop -o "shop-$(date +%F).jsonl"
```

What Netweir won't do is write over a file it can't account for. An output
that's there but that the record has never seen, while the record already
has pages, is refused: its pages' items may be somewhere else, and starting
it afresh would lose what it holds. So is a file that has changed since the
record last saw it (another run, without `deltafetch`, wrote to it), and
one that has grown since the run that wrote it finished cleanly (you added
lines to it). Move it away, write to another path, or start afresh with
`deltafetch_reset=True`. The one case it can't tell apart: lines added by
hand to a file whose last run crashed look just like the half-written end
the crash left, and are cut off with it. A single file in cloud storage is refused too, as
it can't be added to; write a local file, or batches.

A page is remembered once its callback has finished and at least one of its
items has come out of every pipeline and reached the output file. An item a
pipeline or a validate stage dropped doesn't count, and neither does a page
whose callback raised part way: it may have had more to give, so it's
fetched again next run, and the items it gave before the error are written
a second time. Items from callbacks in worker processes and from
link rules' `Item`s count; items an errback or `on_block` yields don't, as
no page gave them.

If the crawl dies, killed or crashed, no item is lost, and an output that
is a single file (or a Parquet output and its parts) has nothing in it
twice. The record keeps how long each output file was, and a digest of its
end, each time it remembers pages, in the same commit; the next run cuts
the file back to that length, and the pages whose items were past it are
fetched again. A Parquet part gets its name only once it's on record with
its pages. With a checkpoint too, the checkpoint's commit always lands
first, so the two never disagree about what's in the file. Batches are
files of their own and aren't cut back: after a crash, the batch being
written may end in a half-written item, and items in it or in batches
finished since the last record are written again by the next run.

With a new record, or one just reset, an output file that's there is
started afresh: every page is about to be fetched again.

Pages are remembered by method, URL and body, as the duplicate filter
knows them, so `?b=2&a=1` and `?a=1&b=2` are one page, two POSTs with
different bodies are two, and a page that redirects is known by the URL
you asked for. When the same product turns up under several URLs, name it
yourself:

```python
yield page.follow(href, callback=self.product, meta={"deltafetch_key": sku})
```

The key is a str or bytes (`"sku-1"` and `b"sku-1"` are one key). Any
falsy value (`""`, `0`, `None`, an empty list) counts as no key, as in
scrapy-deltafetch, and anything else is an error that drops the request,
counted like a callback's error, whether it came from a callback or from
`start()`. `meta={"deltafetch_enabled": False}`
leaves a request out entirely: it's never skipped, and its page is never
remembered.

A request with `dont_filter=True` is fetched whatever it gave before. To
fetch everything again, set `deltafetch_reset=True` for one run, or delete
the directory; either way the output files start afresh with it, except
the part files earlier runs gave a Parquet output (`shop.1.parquet` and
on), which stay where they are: delete them yourself, or a reader that
takes the folder as one dataset reads their items again. A page
that `max_items` stopped part way is fetched again next run, so the items
it gave before the stop are written a second time.

Nothing is ever forgotten on its own: a product whose price changes
tomorrow keeps its old item. If you need changes, not only new pages,
reset now and then.

The record is in memory while the crawl runs: 16 bytes a page, up to
about 40 with the set that holds them, so some 40 MB for a million
products. Pages found during a run wait in Python until their items are on
disk, at 80 to 100 bytes each; with a Parquet output, that's until the end
of the run.

### Coming from scrapy-deltafetch

- Start requests are skipped too. scrapy-deltafetch only looks at what
  callbacks yield, so it fetches a start URL every run; Netweir doesn't, so
  a start URL that is itself a product page is fetched once. Give it
  `dont_filter=True` to fetch it every run.
- A page is remembered once its items have been through the pipelines and
  are in the output, and only if its callback finished. scrapy-deltafetch
  remembers it as soon as the callback yields an item, before any pipeline
  has seen it.
- `dont_filter=True` fetches a remembered page; scrapy-deltafetch skips it
  regardless.
- Output files are added to, run after run, and cut back after a crash.
  Scrapy's feeds append too, but nothing ties them to what the record
  holds.
- Scrapy's `DELTAFETCH_RESET` setting, or `-a deltafetch_reset=1`, is
  `-s deltafetch_reset=true` here.

### Which of the three to use

- a [checkpoint](self-healing.md#checkpoints) carries one crawl on after
  it stops. Run a finished crawl again with the same checkpoint and it
  does nothing at all;
- `deltafetch` is for a crawl you run again and again: every run re-reads
  the listings, and only the pages that gave items are skipped;
- the cache is for writing the spider. Every page comes off your disk, and
  your callbacks run on all of them.

They work together. A checkpoint keeps today's run safe from a crash while
`deltafetch` keeps what every run found. A page is remembered only once the
checkpoint has committed its items, and a request read back from the
checkpoint is fetched even if `deltafetch` has its page, so a crash
between the two loses nothing.
## Keeping what you fetched

Items are what you wanted from a site, but sometimes you need the site
itself: a record you can show someone later, pages to parse again next
month without asking twice, or the exact request that got a strange
answer. Give the crawl a file and it keeps every exchange:

```python
settings = netweir.Settings(warc="crawl.warc.gz", har="crawl.har")
```

or `-s warc=crawl.warc.gz` from the shell. Use either or both.

The WARC file is the archive. It's the format web archives keep (WARC
1.1, each record gzipped on its own; name it `.warc` for no gzip), and
every response the crawl got is in it with the request that asked for it:
each hop of a redirect, every retry and block page, robots.txt and the
sitemaps, and the pages declarative rules followed in Rust. The request is
what Netweir sent, header for header in the order they went out, cookies
included, except logins: `Authorization` and `Proxy-Authorization` are
left out, since archives get shared. Read it back with [warcio](https://github.com/webrecorder/warcio):

```python
from warcio.archiveiterator import ArchiveIterator

with open("crawl.warc.gz", "rb") as f:
    for record in ArchiveIterator(f, check_digests=True):
        if record.rec_type == "response":
            url = record.rec_headers.get_header("WARC-Target-URI")
            status = record.http_headers.get_statuscode()
            html = record.content_stream().read()
```

Bodies are kept the way your callback saw them, decompressed. So a gzipped
page is stored unzipped, with no `Content-Encoding` header and a
`Content-Length` that matches what's there, and the record's digest is of
those bytes. If you need the compressed bytes off the wire, this isn't
them. Response headers come as the HTTP client keeps them: lowercase
names, values byte for byte, and a header the server repeated (two
`Set-Cookie`s, say) with its values side by side. A redirect's body is
kept up to 64 KiB; past that, the record is marked truncated.

The HAR file is for looking. Open your browser's developer tools, go to the
Network panel and drop the file on it (Chrome and Firefox both import HAR):
you'll see every request the crawl made, its headers, the response and how
long it took. Images and other binary bodies are in there base64, as the
format wants.

Three things aren't in either file. A page served from the
[cache](#caching-while-you-develop) wasn't fetched. A page fetched in
Chrome is left out, because Netweir only sees the page after its scripts
ran, never what the server sent. And a request that got no answer (a
timeout, or a body over `max_response_size`) has nothing to record.

Both files are written as the crawl goes, on a thread of their own,
straight from the pages the crawl already holds, so a 50 MB download
doesn't cost another 50 MB to archive. They're opened once your pipelines
have opened, so a crawl that fails to start leaves them as they were.
Without a checkpoint, each run starts them afresh. With one, a resumed crawl adds
to them: if the last run died part way through writing a record, that torn
record is cut off first, so the files stay readable. The HAR file only
becomes valid JSON when the crawl closes it; a resume closes it properly.
If the disk fills up, you get one warning naming the file, the crawl goes
on, and `archive_errors` in the stats counts what didn't get written.
[The design](design/archive.md) has the details.
