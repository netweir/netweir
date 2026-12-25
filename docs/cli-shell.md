# netweir shell

A Python prompt with a fetched page in `page`.

## Usage

```shell
netweir shell [-h] [-c CODE] [--profile PROFILE] [--proxy PROXY]
              [--timeout TIMEOUT] [--header 'NAME: VALUE']
              [url]
```

## Arguments

| Argument | What it is |
|---|---|
| `url` | a URL to fetch, or an HTML file to read |

## Options

| Option | Default | What it does |
|---|---|---|
| `-c` `CODE` |  | evaluate one expression, print it and exit |
| `--profile` `PROFILE` |  | the browser to look like (default chrome) |
| `--proxy` `PROXY` |  | send the request through this proxy |
| `--timeout` `TIMEOUT` | `30.0` | seconds (default 30) |
| `--header` `'NAME: VALUE'` |  | add a request header |

## More

<!-- hand-written: kept when the page is regenerated -->
[Trying a page](shell.md) covers `netweir shell` in full, with examples.
<!-- end of hand-written part -->
