# netweir parse

Run a page through a spider's callback.

## Usage

```shell
netweir parse [-h] [--spider SPIDER] [-c CALLBACK] [-r] [-d DEPTH] [-m JSON]
              [--cbkwargs JSON] [--pipelines] [--noitems] [--nolinks] [-v]
              [-s KEY=VALUE] [-a NAME=VALUE]
              url
```

## Arguments

| Argument | What it is |
|---|---|
| `url` | the page to run through the callback |

## Options

| Option | Default | What it does |
|---|---|---|
| `--spider` `SPIDER` |  | a spider's name or file (the one whose domains cover URL) |
| `-c`, `--callback` `CALLBACK` |  | the method to call (parse, or the rules) |
| `-r`, `--rules` |  | let the rules pick the callback |
| `-d`, `--depth` `DEPTH` | `1` | levels of requests to follow |
| `-m`, `--meta` `JSON` |  | the request's meta |
| `--cbkwargs` `JSON` |  | keyword arguments for the callback |
| `--pipelines` |  | send items through pipelines |
| `--noitems` |  | don't show items |
| `--nolinks` |  | don't show requests |
| `-v`, `--verbose` |  | show every depth level |
| `-s`, `--set` `KEY=VALUE` |  | a setting |
| `-a` `NAME=VALUE` |  | set an attribute of the spider |

## More

<!-- hand-written: kept when the page is regenerated -->
[Projects](project.md) covers `netweir parse` in full, with examples.
<!-- end of hand-written part -->
