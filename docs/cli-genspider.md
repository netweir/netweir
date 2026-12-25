# netweir genspider

Write a new spider from a template.

## Usage

```shell
netweir genspider [-h] [-t TEMPLATE] [-l] [--force] [name] [domain]
```

## Arguments

| Argument | What it is |
|---|---|
| `name` | the spider's name, and its file's |
| `domain` | the site's domain, or a URL to start from |

## Options

| Option | Default | What it does |
|---|---|---|
| `-t`, `--template` `TEMPLATE` | `basic` | basic, crawl, sitemap, xmlfeed or csvfeed |
| `-l`, `--list` |  | list the templates |
| `--force` |  | write over a file that's there |

## More

<!-- hand-written: kept when the page is regenerated -->
[Projects](project.md) covers `netweir genspider` in full, with examples.
<!-- end of hand-written part -->
