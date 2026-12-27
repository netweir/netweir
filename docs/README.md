# Netweir documentation

## Get started

- [Getting started](getting-started.md): install, fetch a page, write and run a spider.
- [Trying a page](shell.md): the page Netweir gets, on stdout, in your browser or at a Python prompt.
- [Projects](project.md): `startproject`, `genspider`, `list`, `parse`, `check` (Scrapy's contracts) and `version`.
- [Moving from Scrapy](migrate-scrapy.md): one spider ported line by line, what maps to what, and what stays behind.
- [Moving from requests and Beautiful Soup](migrate-beautiful-soup.md): the same find_all code on a page fetched as Chrome, and the two differences.
- [Moving from Playwright](migrate-playwright.md): port a browser script, with what maps to what and when you can drop the browser.
- [Moving from Scrapling](migrate-scrapling.md): the same spider and selectors, adaptive selectors as tracked ones, and what maps to what.

## Tutorials

- [Tutorial: your first spider](tutorial-first-spider.md): walk a shop's pages, open each book, save 1,000 books to a file, in about 15 minutes.
- [Tutorial: crawl with a checkpoint](tutorial-checkpoints.md): stop a crawl partway and finish it later, every book once.
- [Tutorial: scrape behind a login](tutorial-login.md): log in through a form, keep the session, and crawl as a logged-in visitor.
- [Tutorial: scrape a page that needs JavaScript](tutorial-javascript.md): find the data in the page's scripts, or render it in Chrome, and know which to reach for.
- [Tutorial: run your spider as a service](tutorial-serve.md): schedule the first tutorial's spider as a job, watch it, and fetch its items.
- [Tutorial: get past a block](tutorial-blocks.md): watch a crawl get blocked by a challenge, then let Chrome pass it once for the whole crawl.

## Guides

- [Fetching pages](fetching.md): query strings, logins, redirects, timeouts and certificates.
- [Forms, logins and APIs](forms.md): POST and other methods, form submission, JSON APIs.
- [Sessions and cookies](sessions.md): a client's cookies, storage state files, logging in with Chrome and crawling over HTTP, several users in one crawl.
- [Selecting](selecting.md): CSS, XPath and Beautiful Soup style queries; changing the page; elements like one you found; JMESPath over JSON.
- [Reading what a page says](reading.md): structured data, articles as Markdown, prices, dates, and data in scripts.
- [XML, feeds and CSV](xml.md): XML responses, namespaces, the limits on hostile XML, XMLFeedSpider and CSVFeedSpider.
- [Crawling](crawling.md): spiders, requests, sitemaps, running a crawl and being polite, and coming from Scrapy.
- [Recrawling and archiving](recrawling.md): a cache while you develop, skipping what earlier runs got, and WARC and HAR archives.
- [Items: pipelines, files and exporters](pipelines.md): pipelines, downloading files and images, and writing items out.
- [Middlewares, signals and workers](extending.md): downloader and spider middlewares, signals, and callbacks in worker processes.
- [Checking and watching a crawl](monitoring.md): validating items, checks at the end, and a running crawl's stats.
- [Declarative spiders](declarative.md): items and rules that run in Rust.
- [Item loaders](loaders.md): filling items as Scrapy's loaders do, with input and output processors.
- [Browser](browser.md): drive Chrome for pages that need JavaScript.
- [Forms, frames, dialogs and downloads](browser-interaction.md): scrolling endless feeds, filling forms, frames, dialogs, popups and downloads in the browser.
- [A page's requests: watching, blocking and tracing](browser-network.md): what a page fetched, blocking and changing its requests, HAR replay and tracing.
- [Steps](steps.md): clicks, typing, scrolling and waits a request does in Chrome before its callback, as data; coming from Zyte API, scrapy-playwright, Scrapling or Crawlee.
- [A page's environment](environment.md): viewport, screen, phones, language, time zone, location, permissions and the rest, the same everywhere a site looks.
- [Self-healing](self-healing.md): blocks, checkpoints, tracked selectors and repair proposals.
- [One crawl, many machines](distributed.md): processes on several machines sharing one queue in Redis.
- [Running spiders as a service](serve.md): `netweir serve`, jobs scheduled, watched and cancelled over HTTP, as with scrapyd.

## Data and AI

- [Auto-extraction](extraction.md): products, listings, job postings and articles read without selectors, in the common item schema, with one wrong field pinned by a selector.
- [Fields a language model reads](llm.md): `netweir.llm.extract`, for pages no auto-extraction type covers: describe the fields, and Claude reads them.
- [Netweir for AI agents](mcp.md): `netweir mcp`, an MCP server that lets Claude, Cursor and other agents fetch pages and read them as Markdown, chunks or data.

## Reference

- [Settings](settings.md): every setting and its default.
- [Python API: Fetching](api-fetching.md): `get`, `post`, `request`, `Client`, `Page` and the rest, with every signature.
- [Python API: Selecting](api-selecting.md): `Node`, `Selection`, `markdown`, `chunks` and the query errors.
- [Python API: Crawling](api-crawling.md): `Spider`, `Settings`, `Item`, rules, queues, exports and the crawl's exceptions.
- [Python API: Browser](api-browser.md): `browser`, `Browser`, `BrowserPage`, frames, dialogs, downloads and devices.
- [Python API: Extraction](api-extraction.md): `auto`, `llm`, `Price` and the value parsers.
- [netweir crawl](cli-crawl.md): run a spider.
- [netweir queue](cli-queue.md): feed, look at or clear a crawl's shared queue.
- [netweir fetch](cli-fetch.md): fetch a page and write its body to stdout.
- [netweir extract](cli-extract.md): read a page's product, job, article or other item without selectors, as JSON.
- [netweir view](cli-view.md): open the page Netweir gets in your browser.
- [netweir shell](cli-shell.md): a Python prompt with a fetched page in `page`.
- [netweir install](cli-install.md): download a browser for Netweir to drive.
- [netweir serve](cli-serve.md): run spiders as jobs over an HTTP API, as scrapyd does.
- [netweir mcp](cli-mcp.md): serve Netweir's reading to an AI agent over MCP, on stdin and stdout.
- [netweir startproject](cli-startproject.md): make a project: spiders/ and a README.
- [netweir genspider](cli-genspider.md): write a new spider from a template.
- [netweir list](cli-list.md): the spiders in this project.
- [netweir check](cli-check.md): run the contracts in callbacks' docstrings.
- [netweir parse](cli-parse.md): run a page through a spider's callback.
- [netweir version](cli-version.md): Netweir's version.
- [How Netweir looks like a browser](how-fingerprints-work.md): what a site sees before your request, where each browser profile comes from, and how CI checks it against the real browser.
- [How a tracked selector finds its element again](how-tracking-works.md): what Netweir remembers, how candidates are scored, and when it returns nothing rather than guess.
- [How Netweir does HTTP/3 and encrypted ClientHello](how-http3-works.md): when each browser profile moves to HTTP/3, the QUIC stack it runs, and ECH.
- [Glossary](glossary.md): the words these docs use with a meaning of their own.

- [Questions people ask](faq.md): licence, Python versions, browsers, JavaScript, robots.txt, the Cloud, AI keys and security reports.
- [Troubleshooting](troubleshooting.md): what you see, why, and what to do, for the problems people meet first.

## Project

## Project

The designs behind it, for anyone working on Netweir:

- [design/v0.1.md](design/v0.1.md): the engine, the parser and the first release.
- [design/security.md](design/security.md): what Netweir trusts, the defences against hostile pages, and their limits.
- [design/browser.md](design/browser.md): the Chrome driver.
- [design/network.md](design/network.md): reading what a Chrome page fetches, and blocking or changing its requests.
- [design/dialogs.md](design/dialogs.md): a Chrome page's dialogs, popups and downloads.
- [design/steps.md](design/steps.md): a request's steps in Chrome, the prior art they're drawn from, and why they run in the engine.
- [design/environment.md](design/environment.md): a Chrome page's screen, window, device, language, clock and place, and what was measured to keep them consistent.
- [design/requests.md](design/requests.md): requests other than GETs.
- [design/fetch-policy.md](design/fetch-policy.md): timeouts, redirects, logins and certificates, per request and per crawl.
- [design/workers.md](design/workers.md): callbacks in worker processes.
- [design/cache.md](design/cache.md): the development cache.
- [design/shell.md](design/shell.md): the fetch, view and shell commands.
- [design/hooks.md](design/hooks.md): middlewares, spider middlewares, signals, from_crawler and pipeline lifecycles.
- [design/exports.md](design/exports.md): JSON, XML, cloud storage and batches.
- [design/files.md](design/files.md): downloading the files and images items link to, through the crawl.
- [design/monitoring.md](design/monitoring.md): item validation and end-of-crawl checks.
- [design/metrics.md](design/metrics.md): live stats, the progress line and the metrics endpoint.
- [design/proxies.md](design/proxies.md): proxy pools, rotation and health.
- [design/http3.md](design/http3.md): HTTP/3 through Firefox's own QUIC stack, what matches Firefox and what doesn't yet.
- [design/sessions.md](design/sessions.md): the cookie jar, named jars, storage state and handing cookies between Chrome and HTTP.
- [design/scrapy.md](design/scrapy.md): Netweir as Scrapy's download handler.
- [design/archive.md](design/archive.md): WARC and HAR files of what a crawl fetched.
- [design/helpers.md](design/helpers.md): prices, dates and the data in a page's scripts.
- [design/selecting.md](design/selecting.md): editing the tree safely, `find_similar()` and JMESPath.
- [design/xml.md](design/xml.md): XML in the same tree and XPath engine as HTML, namespaces, and what hostile XML may cost.
- [design/loaders.md](design/loaders.md): item loaders, and why they're Netweir's own rather than the itemloaders package.
- [design/threads.md](design/threads.md): what kept threads from scaling on free-threaded Python, and what replaced it.
- [design/content.md](design/content.md): finding a page's main content, reading it as an article, Markdown, and chunks for retrieval.
- [design/extraction.md](design/extraction.md): auto-extraction, its sources and field readers, and pinning a field.
- [design/distributed.md](design/distributed.md): one crawl shared by many machines through Redis.
- [design/serve.md](design/serve.md): the job service.
- [design/project.md](design/project.md): projects, generated spiders, contracts and the other Scrapy-style commands.
