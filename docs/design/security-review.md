# Security review, December 2026

A review of what a hostile site, proxy or input file can do to the person
running Netweir, made on 24 December 2026 against `main` at `8c058528`.
The HTML parser had its own review in November
([Parsec's wiki](https://github.com/parsec-html/parsec/wiki/Security-review));
this one leaves the parser out. [security.md](security.md) is the
assurance case it was checked against, and has been corrected where the
review found it said more than the code did.

Nothing found lets a site write outside a folder the user chose, get past
certificate checks or run code on the user's machine. Eight findings, all
medium or low, were fixed or written down in the same pull request as this
page.

## Findings

| # | Severity | What | Now |
|---|---|---|---|
| 1 | Medium | A crawl's check for paths that repeat themselves (`traps::repeats`) took time in the square of a path's segments, under the lock every other request waits on, so a page with one link of a million segments could stall the crawl. | Runs of up to 16 segments are looked for, which keeps it linear, and the check runs before the lock. A test times a million-segment path. |
| 2 | Medium | The MCP server read responses with no size limit, so a site answering without end could exhaust the memory of a server that lives as long as its agent. | It reads 64 MiB at most, as a crawl does. Tested. In Chrome the whole page reaches Netweir before it's measured, so there the limit protects the agent, not Netweir's memory; that's a known limit in security.md (foothillsdigital found it in review). |
| 3 | Low to medium | WARC and HAR archives were created with the default mode (0644 under the usual umask), though they hold the crawl's cookies and the forms it sent; a comment and security.md said logins stayed out of them. | Created `0600`, as checkpoints are, with a test. security.md says what an archive holds. |
| 4 | Low | A redirect to another origin dropped the caller's `Authorization` but kept a `Cookie` or `Proxy-Authorization` header the caller set. | Both are dropped too, as curl does, with a test. Other headers the caller set still follow; security.md lists that as a known limit. |
| 5 | Low | security.md said `netweir-core` forbids `unsafe`, which holds only without the `http3` feature that the published wheels turn on. | Corrected, naming the resolver and NSS layers. The resolver's DNS answer parser was read and found bounds-checked. |
| 6 | Low | A CSV written from scraped values can carry a spreadsheet formula (`=HYPERLINK(...)`). | Written down in security.md and the export docs. Values are still written as they are. |
| 7 | Low | Firefox is driven over WebDriver BiDi on a loopback TCP port, where Chrome uses a pipe, so another local user could try to take the session first. | Listed as a known limit; BiDi has no pipe transport. |
| 8 | Low | `netweir install chrome` trusted any download URL Google's index named, where Firefox's archive is checked by a pinned SHA-256. | With Google's index, only a URL under `https://storage.googleapis.com/` is taken. Tested. |

## Checked and found sound

- **Paths a site controls.** The files and images pipelines name files by
  a SHA-1 of the URL with an allowed extension. Downloads are named by the
  browser's random id, never the name a page suggests. Uploads are
  resolved, opened without following links, checked by device and inode
  and copied into a private folder. Feed paths take only `batch` and
  `time`. Zip extraction keeps every entry inside its folder.
- **Work a page controls.** A crawl's 64 MiB cap counts decompressed bytes
  and covers HTTP/3. Redirect bodies stop at 64 KiB and redirects at 20.
  robots.txt is cut at 500 KiB, and gzipped sitemaps are read up to their
  cap only. Images are checked against `max_pixels` before decoding.
- **Secrets.** Checkpoints, caches and storage state are `0600`, with
  SQLite's `secure_delete`. Proxy logins are masked in logs and errors. A
  login in a redirect's URL is dropped. A saved login isn't sent from
  HTTPS to HTTP or off its domain. `netweir.llm` neither logs nor stores
  the user's key.
- **TLS.** `verify=False` is the only way to turn checking off. Both
  HTTP/3 stacks check the certificate against the origin's host, not the
  alternative's, before a request that isn't safe to repeat. ECH fallback
  checks the public name. No flag that ignores certificates reaches either
  browser.
- **The browsers.** Netweir's scripts run in an isolated world (CDP) or a
  sandbox (BiDi), and selectors and stored values are JSON-encoded before
  they reach code that's run. Chrome's sandbox is never turned off.
- **`netweir serve`.** Its token is compared in constant time, other
  origins are refused, the Host must be loopback, spider names can't hold
  `..`, paths are confined, and bodies stop at 1 MiB.
- **`netweir mcp`.** stdio only, and only `http` and `https` URLs, in
  Chrome too.
- **Python.** `pickle` only carries the worker pool's own objects, `eval`
  only the user's own code, nothing runs a shell, and temporary files come
  from `mkstemp`.
- **Panics.** No `unwrap`, `expect` or unchecked slice a remote peer can
  reach was found in the non-test code of `fetch.rs`, `h3.rs`,
  `h3_chrome.rs`, `cookies.rs`, `sitemap.rs` or `tdmrep.rs`.

## Not covered

The Windows resolver FFI in `https_rr.rs`; `unsafe` in `netweir-py`'s
`node.rs`, `netweir-dom` and the browser launcher; the Redis queue and
checkpoint deserialisation; frame limits inside wreq, quiche and neqo;
`decode.rs`; and how a login in a first, unredirected URL is hidden in
messages. They're the next review's starting point.
