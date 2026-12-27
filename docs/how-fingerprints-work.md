# How Netweir looks like a browser

Before a site reads a single header, it has already seen how your client
opened the connection. That first exchange is different for every HTTP
library and every browser, and bot protection reads it. This page is
about what's in it, where Netweir's copy of each browser comes from, and
how we keep it honest.

## What a site sees first

Three layers give a client away, each before your request's content.

**The TLS handshake.** The first message a client sends, the ClientHello,
lists the cipher suites it accepts, the extensions it supports and the
order it sends them in, the key-exchange groups it offers and the key
shares it guesses at, its signature algorithms, the protocols it asks
for over ALPN, and a few odder fields: certificate compression,
encrypted ClientHello, record size limits. JA4 condenses most of this
into one string, and a Python library's string looks nothing like
Chrome's. Browsers also add GREASE values (random, meaningless entries a
server must ignore), and Chrome shuffles its extension order on every
connection. A client that doesn't do the same is easy to spot.

**HTTP/2.** Once the connection is up, a browser sends its HTTP/2
settings in a particular order with particular values, opens its stream
with a particular window update, and orders its pseudo-headers
(`:method`, `:authority`, `:scheme`, `:path`) its own way. The Akamai
fingerprint condenses those. HTTP/3 has the same layer again over QUIC,
with transport parameters and QPACK in place of the HTTP/2 settings.

**The headers.** Which headers, in what order, with what values:
`sec-ch-ua` and the other client hints, `sec-fetch-*`, `accept` as the
browser sends it for a page, an image or a `fetch()`, and
`accept-encoding`. They differ between a navigation, a form post and an
image, and between the first visit and the one after a cookie was set.

## Where Netweir's copy comes from

None of it is written by hand. For each browser version, a recording
server ([`netweir-fingerprint`](https://github.com/netweir/netweir/tree/main/crates/netweir-fingerprint))
takes connections and writes down everything above, byte for byte. The
real browser visits it, a fresh copy each time, through a set of
scenarios (for Chrome and Firefox, [`scripts/record/record.py`](https://github.com/netweir/netweir/blob/main/scripts/record/record.py)
drives it over WebDriver): page navigations with and without cookies, redirects
within a site and across sites, forms and `fetch()` posts, images, HTTP
authentication, HTTP/1.1, HTTP/3, resumed connections and 0-RTT.

What the server saw becomes a profile: a TOML file of settings, and the
recordings themselves, side by side in
[`profiles/`](https://github.com/netweir/netweir/tree/main/profiles).
Chrome and Firefox are recorded on macOS, Linux and Windows, because
they send different client hints on each, and `profile="chrome"` picks
the recording for the system you run on. Safari is recorded on macOS,
the only place it runs.

## How we know it matches

A profile is only as good as the last time it was checked, so every
check runs on every change. [`tests/fingerprint.rs`](https://github.com/netweir/netweir/blob/main/crates/netweir-core/tests/fingerprint.rs)
points Netweir at the same recording server, runs the same scenarios as
the browser did, and compares each connection with the browser's
recording. Every profile in `profiles/` is replayed against its own
recordings, so a new profile is covered by being there.

The comparison covers the JA4 string, the cipher suites, the set of
extensions, groups, key shares, signature algorithms, supported
versions, ALPN and ALPS, certificate compression, the HTTP/2 settings
and their order, the Akamai fingerprint, header priority and header
order. GREASE values are compared by place, not value, since the
browser picks new ones each time; whether it sends one, and where, is
what counts. For Firefox and Safari, which send their extensions in a
fixed order, the order is checked too. For Chrome, a separate test
checks that Netweir's order changes from one connection to the next, as
Chrome's does. HTTP/3 and QUIC have their own comparisons, down to the
QPACK encoder's choices.

## What it doesn't cover

- **What a page's scripts can see.** The HTTP client doesn't run
  JavaScript, so canvas, WebGL, fonts and the rest of a script's view of
  the browser don't arise. When a site checks those, the request has to
  go through a real browser: [Browser](browser.md) covers Netweir's, and
  [Not looking automated](browser.md#not-looking-automated) what it does
  about the signs of automation.
- **Who's asking.** A perfect handshake from a datacenter IP address
  that sent ten thousand requests this hour is still a datacenter IP
  address sending ten thousand requests. Pacing and proxies are a
  separate matter: see [Self-healing](self-healing.md).
- **Browsers that have moved on.** A profile matches the version it was
  recorded from, and Chrome and Firefox release every four weeks.
  Netweir has added a Chrome profile for each release from 154 to 159,
  and `profile="chrome"` means the newest one your copy of Netweir has.
  An older Netweir keeps sending the version it shipped with, which gets
  less common as people update, so keep Netweir current.
