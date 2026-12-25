# netweir crawl

Run a spider.

Also `netweir runspider`.

## Usage

```shell
netweir crawl [-h] [--url URL]
              [--strategy {automatic,full,navigation,pagination_only,direct_item}]
              [-o OUTPUT] [--batch N] [-s KEY=VALUE] [-a NAME=VALUE]
              [--stats FILE] [--spider SPIDER] [--queue REDIS_URL]
              [--queue-key KEY] [-q]
              file
```

## Arguments

| Argument | What it is |
|---|---|
| `file` | a Python file defining a Spider subclass, a spider's name in a project, or a template: ecommerce, article, job or docs |

## Options

| Option | Default | What it does |
|---|---|---|
| `--url` `URL` |  | where a template starts (give it more than once for several) |
| `--strategy` `{automatic,full,navigation,pagination_only,direct_item}` |  | how far a template goes (default automatic) |
| `-o`, `--output` `OUTPUT` |  | write items to a .jsonl, .json, .xml, .csv or .parquet file |
| `--batch` `N` |  | start a new output file every N items; name them with {batch} in -o |
| `-s`, `--set` `KEY=VALUE` |  | override a setting |
| `-a` `NAME=VALUE` |  | set an attribute of the spider, as a string |
| `--stats` `FILE` |  | write the stats to FILE as JSON at the end |
| `--spider` `SPIDER` |  | which Spider, when the file has several |
| `--queue` `REDIS_URL` |  | share the crawl with other processes through this Redis (redis://host:6379/0) |
| `--queue-key` `KEY` |  | the crawl's name in Redis (default: the spider's) |
| `-q`, `--quiet` |  | only warnings and errors |

## More

<!-- hand-written: kept when the page is regenerated -->
[Crawling](crawling.md#running) covers `netweir crawl` in full, with examples.
<!-- end of hand-written part -->
