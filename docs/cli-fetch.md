# netweir fetch

Fetch a page and write its body to stdout.

## Usage

```shell
netweir fetch [-h] [--headers] [--profile PROFILE] [--proxy PROXY]
              [--timeout TIMEOUT] [--header 'NAME: VALUE'] [--browser]
              [--engine {chrome,firefox}]
              url
```

## Arguments

| Argument | What it is |
|---|---|
| `url` | the page to fetch |

## Options

| Option | Default | What it does |
|---|---|---|
| `--headers` |  | the status line and headers instead of the body |
| `--profile` `PROFILE` |  | the browser to look like (default chrome) |
| `--proxy` `PROXY` |  | send the request through this proxy |
| `--timeout` `TIMEOUT` | `30.0` | seconds (default 30) |
| `--header` `'NAME: VALUE'` |  | add a request header |
| `--browser` |  | load the page in Chrome and take its HTML |
| `--engine` `{chrome,firefox}` |  | load the page in this browser: chrome or firefox (implies --browser) |

## More

<!-- hand-written: kept when the page is regenerated -->
[Trying a page](shell.md) covers `netweir fetch` in full, with examples.
<!-- end of hand-written part -->
