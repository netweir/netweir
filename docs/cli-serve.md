# netweir serve

Run spiders as jobs over an HTTP API, as scrapyd does.

## Usage

```shell
netweir serve [-h] [--project NAME=PATH] [--bind BIND] [--port PORT] [--dir DIR]
              [--max-jobs N] [--keep N] [--username USERNAME]
              [--password PASSWORD] [--insecure-no-auth]
```

## Options

| Option | Default | What it does |
|---|---|---|
| `--project` `NAME=PATH` |  | a spider file, or a directory of them, to serve as project NAME |
| `--bind` `BIND` | `127.0.0.1` | the address to listen on (127.0.0.1) |
| `--port` `PORT` | `6800` | the port to listen on (6800) |
| `--dir` `DIR` | `netweir-serve` | where jobs, logs and items are kept (netweir-serve) |
| `--max-jobs` `N` |  | jobs to run at once (one per CPU) |
| `--keep` `N` | `100` | finished jobs to remember (100) |
| `--username` `USERNAME` |  | require HTTP basic auth (or NETWEIR_SERVE_USERNAME) |
| `--password` `PASSWORD` |  | the password for --username (or NETWEIR_SERVE_PASSWORD) |
| `--insecure-no-auth` |  | allow --bind to a non-loopback address without a username and password |

## More

<!-- hand-written: kept when the page is regenerated -->
[Running spiders as a service](serve.md) covers `netweir serve` in full, with examples.
<!-- end of hand-written part -->
