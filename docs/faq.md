# Questions people ask

## Is Netweir free?

Yes. It's free software under the [GNU AGPL-3.0](https://github.com/netweir/netweir/blob/main/LICENSE):
use it, change it, run it. If the AGPL doesn't suit your company, there's a
[commercial licence](https://netweir.com/licence/) for the same code. No
feature of the library is held back for a paid plan.

## Which Python, and which systems?

Python 3.11 or later, with wheels for Linux, macOS and Windows, free-threaded
3.14 included, so `pip install netweir` needs no compiler.

## Which browsers does it look like?

Chrome 159 by default, or Firefox 162 and Safari 27 with `profile="firefox"`
and `profile="safari"`: the same TLS handshake, HTTP/2 settings and headers
as the real browser. On Linux and Windows, Chrome and Firefox say Linux or
Windows, from recordings made there. [Fetching pages](fetching.md) has the
details.

## Does it run JavaScript?

When a page needs it. `netweir.browser()` drives a real Chrome or Firefox,
and `netweir install chrome` (or `firefox`) fetches the one it's tuned for.
Most pages don't need a browser at all, and a plain fetch is much faster.
See [Browser](browser.md).

## Does it respect robots.txt?

By default, yes: a crawl reads each site's robots.txt and stays out of what
it disallows, skips pages whose owners reserve text and data mining rights
(TDMRep), and paces its requests to how fast the site answers.
`obey_robots` and `obey_tdmrep` in [Settings](settings.md) turn those off,
and Netweir tells you when you have.

## Is there a hosted version?

Not yet. Netweir Cloud, coming in 2027, will run the library for you:
an unblocking API, browser rendering, extraction, proxies and hosted crawls.
The [waitlist](https://netweir.com/cloud/) is open. The library stays free
and whole either way.

## Whose keys do the AI features use?

Yours. Repair proposals and `netweir.llm.extract` call a model with your own
key (`ANTHROPIC_API_KEY`), or any function you pass as `complete=`, a local
model included. Netweir runs no model service of its own. See
[Fields a language model reads](llm.md).

## I use Scrapy.

Your spiders mostly carry over, selectors, pipelines and middlewares
included: [Moving from Scrapy](migrate-scrapy.md) ports a real one.

## How do I report a security problem?

Privately, by email to security@netweir.com or through GitHub's private
vulnerability reporting, as [SECURITY.md](https://github.com/netweir/netweir/blob/main/SECURITY.md)
describes. Please don't open a public issue for it.

## Where do I ask something not here?

[GitHub Discussions](https://github.com/netweir/netweir/discussions) for
questions and ideas, [issues](https://github.com/netweir/netweir/issues) for
bugs.
