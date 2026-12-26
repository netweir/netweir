# Troubleshooting

Each entry is what you see, why, and what to do.

## pip won't install it

**You see** pip saying no version of `netweir` matches, or that it needs a
different Python.

**Why:** Netweir needs Python 3.11 or later, and pip skips releases your
Python can't run.

**Do:** check with `python --version`, and install on 3.11 or later.

## A fetch raises `netweir.Blocked`

**Why:** the page that came back is a bot-protection page (a Cloudflare
challenge, a DataDome captcha and the like), not the one you asked for.
Netweir recognises them so you don't parse a challenge as content.

**Do:** pass `raise_on_block=False` to get the page anyway, with
`page.blocked` naming the vendor. In a crawl, a blocked request is retried
with a new session and your next proxy, and `browser="on_block"` gives it
one go in a real browser. See [Self-healing: blocks](self-healing.md#blocks).

## A crawl finishes with no items

Three usual causes, quickest to check first:

- **robots.txt disallows the pages.** A crawl stays out of what robots.txt
  disallows. Check the site's robots.txt; `obey_robots` in
  [Settings](settings.md) turns this off, and Netweir warns when it is.
- **The selector doesn't match.** Try it on the real page with
  `netweir shell URL` ([Trying a page](shell.md)) and fix it there.
- **The content is drawn by JavaScript.** Compare `netweir fetch URL` with
  `netweir fetch URL --browser`. If only the second has it, the page needs
  a browser: see [Browser](browser.md).

## `netweir.browser()` can't find a browser

**Do:** `netweir install chrome` (or `firefox`) fetches the one Netweir is
tuned for. See [Browser](browser.md).

## Installing Firefox fails on a server

**Why:** Mozilla ships Firefox on Linux as a `.tar.xz` that runs on a
desktop's libraries, and a minimal server or container has neither `xz` nor
those libraries.

**Do:** install them first. On Ubuntu 24.04:

```shell
sudo apt install xz-utils libgtk-3-0t64 libasound2t64 libx11-xcb1 libdbus-glib-1-2
```

## A page raises `ParseTimeout`

**Why:** it took longer than `parse_timeout` (10 seconds by default) to
parse, which is a defence against markup made to be slow.

**Do:** if the page is just very large and you trust it, raise
`parse_timeout` in [Settings](settings.md), or set it to `None` for no limit.

## Sites still spot the browser on a server

**Why:** a server without a GPU reports a software renderer to WebGL, which
is a well-known sign of a server. Netweir warns when Chrome's WebGL renderer
is a software one.

**Do:** see [Browser](browser.md), which covers WebGL without a GPU, or run
the crawl where there's a graphics card.

## Still stuck

Search [GitHub Discussions](https://github.com/netweir/netweir/discussions),
or ask there with what you ran and what came back. A bug goes in
[issues](https://github.com/netweir/netweir/issues).
