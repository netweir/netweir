# netweir mcp

Serve Netweir's reading to an AI agent over MCP, on stdin and stdout.

## Usage

```shell
netweir mcp [-h] [--profile PROFILE] [--proxy PROXY] [--timeout TIMEOUT]
            [--engine {chrome,firefox}]
```

## Options

| Option | Default | What it does |
|---|---|---|
| `--profile` `PROFILE` |  | the browser to look like (default chrome) |
| `--proxy` `PROXY` |  | send requests, and Chrome, through this proxy |
| `--timeout` `TIMEOUT` | `30.0` | seconds (default 30) |
| `--engine` `{chrome,firefox}` |  | the browser tools load pages in with browser=true (default chrome) |

## More

<!-- hand-written: kept when the page is regenerated -->
[Netweir for AI agents](mcp.md) covers `netweir mcp` in full, with examples.
<!-- end of hand-written part -->
