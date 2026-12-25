# netweir queue

Feed, look at or clear a crawl's shared queue.

## Usage

```shell
netweir queue [-h] [--priority PRIORITY] [--dont-filter]
              {push,status,clear} REDIS_URL key [URL ...]
```

## Arguments

| Argument | What it is |
|---|---|
| `action` | add URLs, count what's queued, or empty it (one of `push`, `status`, `clear`) |
| `REDIS_URL` | redis://host:6379/0 |
| `key` | the crawl's queue_key |
| `URL` | for push: URLs, or - to read stdin |

## Options

| Option | Default | What it does |
|---|---|---|
| `--priority` `PRIORITY` |  | for push: higher goes first |
| `--dont-filter` |  | for push: queue URLs even if seen before |

## More

<!-- hand-written: kept when the page is regenerated -->
[One crawl, many machines](distributed.md) covers `netweir queue` in full, with examples.
<!-- end of hand-written part -->
