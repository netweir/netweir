# Checking and watching a crawl

How to know a crawl is doing what you meant: validating items as they're made, checks that fail a crawl when it ends, and watching its stats while it runs.

## Checking items and crawls

A crawl that finishes isn't always a crawl that worked: a redesign can
leave every price empty, and a block can cut a crawl to a tenth of its
pages, and the crawl still ends with "finished". Two things catch that.

### Validating items

`netweir.validate(schema)` is a pipeline stage that checks each item.
`schema` is a dataclass, or a JSON Schema as a dict (for that,
`pip install jsonschema`):

```python
import dataclasses


@dataclasses.dataclass
class Book:
    title: str
    price: float
    stock: int | None = None


class Books(netweir.Spider):
    pipelines = [clean_price, netweir.validate(Book), netweir.export.jsonl("books.jsonl")]
```

With a dataclass, a field without a default must be there, and not None
unless its type allows None (`int | None`, `Any`), and each value must be
of its field's type: `str`, `int`, `float` (an int
is fine), `bool`, `list`, `dict`, `X | None`, and `list[X]` and
`dict[str, X]`, whose contents are checked too. Other annotations aren't
checked, and nor is a field whose type can't be found (one imported only
for type checkers), which is logged when the stage is made.

An item that fails is dropped and counted as `items_invalid` in the stats
(not as `items_dropped`, though `item_dropped` listeners hear of it). With
`validate(schema, drop=False)` it's kept, and a dict item gets its errors
added to an `_errors` field, such as `["price: required"]`. Either way,
`spider.invalid_fields` counts the errors by field, as `{"price": 12}`,
with list positions and numeric keys as `*` (`offers.*.price`), and the first error for
each field is logged with the page it came from. `items_validated` counts
the items checked, once each however many validate stages there are. The
`_id` a checkpoint adds and `_errors` aren't validated, so a schema that
allows no other properties still works.

### Checks at the end

`checks` run once the crawl has ended, whether it ran out of pages or a
limit stopped it:

```python
class Books(netweir.Spider):
    checks = [
        netweir.Checks(
            min_items=900,
            max_error_rate=0.02,
            coverage={"title": 1.0, "price": 0.95},
            finish_reasons=("finished",),
        )
    ]
```

| check | fails when |
|---|---|
| `min_items` | fewer items than this |
| `max_error_rate` | failed fetches and callback errors, out of pages fetched or served by a middleware plus failed fetches, are more than this fraction |
| `max_invalid` | items that failed `validate`, out of those it checked, are more than this fraction |
| `coverage` | a field is there, and not empty, in less than its fraction of items (None, "", [] and {} are empty) |
| `finish_reasons` | the crawl ended for another reason, such as a limit |

A check can also be a function of `(stats, spider)`, sync or async. It
passes by returning None or True, and fails by returning False, a
message, a list of messages, or anything else. One that raises counts as
failed. `checks` can be one check rather than a list.

Checks run once the output files are complete, so a check can read them.
After the run, `spider.check_failures` lists what failed (it's empty if
every check passed), `stats["checks_failed"]` counts it, and each failure
is logged as a warning. They're ready before `closed()` and the
`spider_closed` signal, so a handler can send them on by email or chat.
`netweir crawl` exits with status 1 when a check failed, so a scheduler or
CI job notices.

The stats and counts are the run's own. A crawl resumed from a checkpoint
checks only what that run did, so `min_items` and `coverage` judge part
of the whole; set them for one run's share, or check the output file in
a check of your own.

Every crawl counts its fields, checks or not: `spider.coverage` is
`{field: items it was present and not empty in}`, to set beside
`stats["items"]`.

## Watching a crawl as it runs

A crawl that runs for hours shouldn't keep you guessing until it ends.
Every 60 seconds it logs where it's got to:

```
INFO crawled 1520 pages (at 412 pages/min), scraped 1490 items (at 405 items/min); 3 errors, 2210 queued, 64 in flight, 41.2 MiB received
```

The rates are since the line before. Errors are failed fetches plus
exceptions in callbacks and pipelines. `stats_interval` changes how often
the line comes, and `stats_interval=None` stops it.

### Reading the stats from your spider

`spider.stats` is live. Read it in a callback, a pipeline or a signal
handler and you get the numbers as they stand at that moment; once the
crawl ends, it holds the final stats. It reads like a dict
(`self.stats["items"]`, `dict(self.stats)`) and has Scrapy's stats
collector methods. `get_stats()` gives you every number from one moment
as a plain dict, where `dict(self.stats)` reads each one as it goes;
hand `get_stats()` to `json.dumps` while the crawl runs. Once it has
ended, `spider.stats` is a dict holding the final stats, as it was before
it went live, so `json.dumps`, `pickle` and `copy` work on it directly.
It's read-only: setting a key raises `TypeError`. You can keep counts of
your own beside Netweir's:

```python
class Shop(netweir.Spider):
    def parse(self, page):
        if page.css(".out-of-stock"):
            self.stats.inc_value("out_of_stock")
        self.stats.max_value("biggest_page", len(page.body))
        ...
```

`get_value(key, default)`, `set_value`, `inc_value(key, count=1,
start=0)`, `max_value` and `min_value` work as Scrapy's do, and take its
`spider=` argument too. Your stats end
up wherever Netweir's do: the dict `run()` returns, `--stats`, the last
log line, checks, and the endpoint below. Netweir's own names (`items`,
`fetched` and the rest) are refused, so a typo can't quietly overwrite
the real count.

With workers, a callback's writes travel back with its results and land
in the main process, so the totals cover every worker. A read inside a
worker only sees that worker's own writes.

### From outside: a metrics endpoint for Prometheus

Set `metrics_port` and the crawl serves its stats over HTTP while it
runs:

```
netweir crawl shop.py -o items.jsonl -s metrics_port=9410
curl http://127.0.0.1:9410/metrics
curl http://127.0.0.1:9410/stats.json
```

`/metrics` is Prometheus' text format. Each count is a counter called
`netweir_<stat>_total` (`netweir_fetched_total`, `netweir_items_total`,
`netweir_callback_errors_total`...), the queue and the requests in flight
are the gauges `netweir_queued` and `netweir_in_flight`, and
`netweir_start_time_seconds` is when the crawl started. Your own numeric
stats are one family, `netweir_custom_stat{stat="out_of_stock"}`. Every
sample is labelled with `spider` and `process` (host name and process
id). Point a Prometheus job at it:

```yaml
scrape_configs:
  - job_name: netweir
    static_configs:
      - targets: ["127.0.0.1:9410"]
```

`/stats.json` gives the same numbers as JSON, with how long the crawl has
been going. `metrics_port=0` takes any free port and logs which.

It listens on 127.0.0.1, so only this machine can read it. To let
Prometheus on another machine in, set `metrics_host` (`"0.0.0.0"`, say).
There's no password, and the crawl logs a warning saying so: anyone who
can reach the port can read the counts and the spider's name, though no
URLs, items or settings. Keep the port behind a firewall, or behind a
proxy that asks for credentials. Requests from web pages are refused,
as `netweir serve` refuses them. On an address other than 127.0.0.1, a
request has to name the endpoint by an IP address or by one of the names
in `metrics_allowed_hosts` (`("metrics.example.com",)`, say): a web page
can't then reach it under a name of its own pointed at your address. If the port is taken, the crawl stops
before it fetches anything, rather than running unwatched.

`netweir crawl --stats FILE` rewrites the file every 5 seconds while the
crawl runs, with `finish_reason` set to null until it ends. That's how
[`netweir serve`](serve.md#watching-and-fetching) shows a running job's
stats.

### Workers, shared queues and checkpoints

With workers, there's one set of stats: everything is counted in the
main process. With a [shared queue](distributed.md), each process has its
own stats, its own log line and its own endpoint, so give each process on
one machine its own port. The `process` label keeps them apart, and
Prometheus adds them up:

```
sum by (spider) (rate(netweir_fetched_total[5m]))
```

A crawl resumed from a checkpoint counts from zero again, as its stats
always have. Prometheus sees that as a restart, and `rate()` copes.
