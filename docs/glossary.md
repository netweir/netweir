# Glossary

The words these docs use with a meaning of their own.

**Auto-extraction.** Reading a product, article, job posting or other page
type as fields without writing selectors: `page.extract(netweir.auto.Product)`.
See [Auto-extraction](extraction.md).

**Block.** A page a site's bot protection sent instead of the one you asked
for, such as a Cloudflare challenge. Netweir recognises the block pages of the
common vendors, retries, and with `browser="on_block"` lets a real browser
past. See [Self-healing: blocks](self-healing.md#blocks).

**Checkpoint.** A folder where a crawl keeps its state, so running it again
after a stop or a crash carries on where it was. See
[Self-healing: checkpoints](self-healing.md#checkpoints).

**Declarative spider.** A spider described as items and rules
(`netweir.Item`, `netweir.Follow`) instead of callbacks, which then runs in
Rust. See [Declarative spiders](declarative.md).

**Deltafetch.** A setting that skips pages that already gave an item on an
earlier run, so a daily crawl fetches only what's new. See
[Crawling](crawling.md).

**Engine.** The browser `netweir.browser()` drives: `"chrome"` (the default)
or `"firefox"`. See [Browser](browser.md).

**Fingerprint.** What a site can learn about the client from the first bytes
of the connection: the TLS handshake, the HTTP/2 settings, the order of the
headers. Netweir's match a real browser's. See [Fetching pages](fetching.md).

**MCP.** The Model Context Protocol, which AI agents use to call tools.
`netweir mcp` is a server that lets an agent fetch and read pages. See
[Netweir for AI agents](mcp.md).

**Node.** One element of a parsed page, which answers CSS, XPath and Beautiful
Soup style queries. A `Page` is the root node plus the response. See
[Selecting](selecting.md).

**Profile.** The browser a fetch looks like on the wire: `"chrome"`,
`"firefox"` or `"safari"`, each recorded from the real browser. See
[Fetching pages](fetching.md).

**Repair proposal.** A replacement selector a language model suggests when a
tracked selector broke. Netweir checks it on the page and never applies it
itself. See [Self-healing: repair proposals](self-healing.md#repair-proposals).

**Selection.** The list a query returns, with `.get()` for the first result
and `.getall()` for all of them, as in parsel. See [Selecting](selecting.md).

**Shared queue.** A crawl's queue kept in Redis, so processes on several
machines work through one crawl. See [One crawl, many machines](distributed.md).

**Steps.** Clicks, typing, scrolls and waits a request does in a browser
before its callback, written as data. See [Steps](steps.md).

**TDMRep.** A standard for site owners to reserve text and data mining
rights. Crawls skip pages that reserve them, unless you turn `obey_tdmrep`
off. See [Settings](settings.md).

**Tracked selector.** A selector given a name (`track="price"`), so Netweir
remembers what its element looked like and finds it again after a redesign.
See [Self-healing: tracked selectors](self-healing.md#tracked-selectors).

**Trap.** A part of a site that would keep a crawler busy for ever, such as
links whose path repeats itself each time it's followed (`/a/b/a/b/a/b`).
Netweir refuses those, and `max_depth` and `max_pages_per_domain` bound the
rest. See [Self-healing: traps](self-healing.md#traps).
