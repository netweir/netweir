# How Netweir does HTTP/3 and encrypted ClientHello

Most HTTP clients never touch HTTP/3. Browsers move to it as soon as a
site offers it, so a client that stays on HTTP/2 forever, at a site where
every Chrome is on QUIC, stands out without sending a single wrong byte.
This page covers how Netweir moves to HTTP/3 the way each browser does,
what it runs to do it, and encrypted ClientHello. [Fetching:
HTTP/3](fetching.md#http3) has the options; the design notes in
[design/http3.md](design/http3.md) have every detail and every known
difference.

## When it moves

A site says it speaks HTTP/3 in an `Alt-Svc` header, or ahead of time in
its HTTPS DNS record. What happens next is where browsers differ, and
Netweir follows the profile you picked:

- **Firefox** proves the new route with a QUIC connection first. Once
  it's up, a request gives it 100 ms before going over TCP instead, and
  a site whose QUIC fails stays on TCP.
- **Chrome** starts QUIC and TCP together from the next request on, or
  from the first when the DNS record offers HTTP/3, and takes whichever
  is ready first. A QUIC failure is left alone for 10 seconds, then
  longer each time, up to half an hour.
- **Safari** stays on the TCP connection it has, moves when it opens a
  new one (or at once, from the DNS record), and gives QUIC 250 ms
  before starting TCP too.

On a connection that resumes, all three send a GET in 0-RTT, before the
handshake finishes, and hold a POST back until it has, because a
request sent that early can be replayed. Netweir does the same.

Because it's the next request that moves, HTTP/3 shows on a `Client` or
in a crawl, which remember what each site offered, more than in a single
`netweir.get()`.

## What it runs

Copying a browser's first packets isn't enough. Its QUIC stack keeps
talking for the whole connection, and its choices show. So for each
browser, Netweir runs the closest code there is:

- **Firefox profiles** run Firefox's own QUIC and HTTP/3: Mozilla's
  neqo, its NSS binding and NSS itself, at the versions that Firefox
  release ships, set up the way Firefox sets them up, setting by
  setting.
- **Chrome profiles** run a fork of Cloudflare's quiche that sends
  Chrome's first packets. After those, congestion control, pacing and
  ACK timing are quiche's, not Chrome's.
- **Safari profiles** use the same fork, set up to send what Safari was
  recorded sending. Safari's QUIC is Apple's and isn't public, so this is
  the closest match Netweir can make, and where the recording couldn't
  settle something (when Safari gives up on an idle connection, say),
  Netweir has had to choose.

Each is held to recordings of the real browser by the same kind of test
as the TLS and HTTP/2 fingerprints ([How Netweir looks like a
browser](how-fingerprints-work.md)): the QUIC packets, the transport
parameters and their order, the HTTP/3 settings, and the QPACK
encoder's choices.

## Encrypted ClientHello

A TLS handshake normally names the site in plain text: anyone on the
path can read which site you're visiting. Encrypted ClientHello (ECH)
hides it. The site publishes a key in its HTTPS DNS record, and the
client sends two ClientHellos in one: an outer one naming only a shared
front, and an inner one, encrypted with that key, naming the real site.

Browsers that support ECH also send ECH GREASE on every connection to a
site without a key: an extension shaped like ECH, carrying random bytes.
Because they always send something, a site can't tell by ECH alone who
has a key. A client that never sends it doesn't look like Firefox.

Firefox profiles do both, over QUIC and over TCP. They send ECH GREASE
on every connection, padded the way Firefox pads it. When a site's DNS
record has an ECH key, they use it, inner ClientHello and all. Firefox's
inner hello is built by NSS, and Netweir's TCP connections by BoringSSL,
so Netweir's BoringSSL is changed to write the inner hello in NSS's
order. Recordings of Firefox's own ECH, decrypted with a key the test
holds, are the reference, and
[`tests/ech_tcp.rs`](https://github.com/netweir/netweir/blob/main/crates/netweir-core/tests/ech_tcp.rs)
checks Netweir's bytes against them, then finishes real handshakes with
a server holding the key.

## The limits

- **One address.** Netweir tries only the first address a host name
  resolves to, where browsers race several.
- **A proxy keeps it on TCP.** No browser sends QUIC through a proxy, so
  a `proxy` (or a system proxy for https) keeps every request on TCP.
  So does `http3=False`.
- **Older profiles stay on HTTP/2.** Only the newest Chrome and Firefox
  profiles move to HTTP/3.
- **A build from source leaves it out** unless asked for. The wheels
  `pip install netweir` installs have it.
