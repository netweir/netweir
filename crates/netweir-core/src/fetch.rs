// SPDX-License-Identifier: AGPL-3.0-only
// Copyright 2026 James Conway and the Netweir contributors
//! Making requests that look like the profile's browser made them.

use std::collections::{HashMap, HashSet};
use std::fmt;
#[cfg(feature = "http3")]
use std::ops::ControlFlow;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

use bytes::Bytes;
use netweir_browser::steps::Outcome;
use url::Url;
use wreq::header::{HeaderMap, HeaderName, HeaderValue, LOCATION, OrigHeaderMap, SET_COOKIE};
use wreq::{Proxy, Uri, Version, redirect};
use wreq_proto::ext::{OnPreserveHeaderCallback, ReasonPhrase};

use crate::archive::{Archive, Exchange};
use crate::cookies::{self, Jar};
use crate::decode::decode;
use crate::profile::{Profile, Shape};

#[derive(Debug, Clone)]
pub struct FetchOptions {
    pub profile: Profile,
    /// `http://`, `https://` or `socks5://` URL of a proxy for every request.
    pub proxy: Option<String>,
    /// Whole-request limit, connect to last body byte.
    pub timeout: Duration,
    /// Check the server's certificate. Off only for a host whose
    /// certificate nothing vouches for (a test server, an appliance).
    /// Checking happens on the client: nothing on the wire changes.
    pub verify_certificates: bool,
    /// PEM certificates of the CAs to trust in place of the bundled roots,
    /// for hosts an internal CA vouches for. None trusts the bundled roots
    /// of the profile's browser: Mozilla's for Firefox, the Chrome Root
    /// Store for Chrome and Safari.
    pub ca_certificates: Option<Vec<u8>>,
    /// Redirects followed before a request fails with `TooManyRedirects`;
    /// a request's own `Policy::max_redirects` replaces it. Chrome's is 20.
    pub max_redirects: u32,
    /// The most bytes of a response body to read, after decompression; a
    /// larger one fails with `TooLarge`. None reads any size.
    pub max_body: Option<u64>,
    /// Keep cookies: send the ones responses set. Off for a caller that
    /// manages cookies itself (Scrapy's cookie middleware), so they aren't
    /// sent twice.
    pub cookies: bool,
    /// With no `proxy`, use the system's (its environment variables, and on
    /// macOS and Windows its settings), as a browser does. Off for a caller
    /// that has already decided whether to use a proxy (Scrapy's proxy
    /// middleware), or a request it sent direct would go through one.
    pub system_proxy: bool,
    /// Where every request sent and the response it got are kept.
    pub archive: Option<Archive>,
    /// Move to HTTP/3 where the profile's browser would: after a site's
    /// Alt-Svc, for a profile that has HTTP/3, with no proxy. Off keeps
    /// every request on TCP. Only builds with the `http3` feature have
    /// HTTP/3 at all.
    pub http3: bool,
    /// Names resolved to these addresses rather than by the system's
    /// resolver, as curl's `--resolve` does: for tests, or to send a site's
    /// requests to one of its servers. A port in the address is used for
    /// URLs that give none.
    pub resolve: Vec<(String, std::net::SocketAddr)>,
    /// Answers to HTTPS record queries by query name, as the raw DNS
    /// responses the system's resolver would give, in place of asking it:
    /// for tests. An entry under the empty name holds a delay before any
    /// answer, in milliseconds as text, as a slow resolver.
    #[doc(hidden)]
    pub https_records: HashMap<String, Vec<u8>>,
    /// Certificates (DER) taken as if a root store bundled them, for
    /// tests: a root that only one browser's store holds decides what a
    /// profile trusts, which real roots can't show offline.
    #[doc(hidden)]
    pub extra_built_in_roots: Vec<(crate::profile::Roots, Vec<u8>)>,
    /// Roots (DER) and the date, in seconds since the Unix epoch, after
    /// which Firefox stops trusting certificates issued under them, as if
    /// NSS's builtins said so (CKA_NSS_SERVER_DISTRUST_AFTER): for tests,
    /// with `extra_built_in_roots`.
    #[doc(hidden)]
    pub extra_distrust_after: Vec<(Vec<u8>, i64)>,
}

impl FetchOptions {
    pub fn new(profile: Profile) -> FetchOptions {
        FetchOptions {
            profile,
            proxy: None,
            timeout: Duration::from_secs(30),
            verify_certificates: true,
            ca_certificates: None,
            max_redirects: MAX_REDIRECTS,
            max_body: None,
            cookies: true,
            system_proxy: true,
            archive: None,
            http3: true,
            resolve: Vec::new(),
            https_records: HashMap::new(),
            extra_built_in_roots: Vec::new(),
            extra_distrust_after: Vec::new(),
        }
    }
}

/// A jar as one request sees it: what the request's context lets it
/// carry and set, in the order the profile's browser sends cookies.
#[derive(Clone)]
struct JarView {
    jar: Arc<Jar>,
    newest_first: bool,
    context: cookies::Context,
}

impl wreq::cookie::CookieStore for JarView {
    fn set_cookies(&self, cookie_headers: &mut dyn Iterator<Item = &HeaderValue>, uri: &Uri) {
        let Ok(url) = Url::parse(&uri.to_string()) else {
            return;
        };
        for value in cookie_headers {
            if let Ok(value) = value.to_str() {
                self.jar.set_cookie(value, &url, &self.context);
            }
        }
    }

    fn cookies(&self, uri: &Uri, version: Version) -> wreq::cookie::Cookies {
        let Ok(url) = Url::parse(&uri.to_string()) else {
            return wreq::cookie::Cookies::Empty;
        };
        let pairs = self.jar.header(&url, &self.context, self.newest_first);
        if pairs.is_empty() {
            return wreq::cookie::Cookies::Empty;
        }
        // Over HTTP/2 each cookie is a field of its own, as Chrome's HPACK
        // encoder splits the header into crumbs.
        if matches!(version, Version::HTTP_2 | Version::HTTP_3) {
            wreq::cookie::Cookies::Uncompressed(
                pairs
                    .iter()
                    .filter_map(|p| HeaderValue::from_str(p).ok())
                    .collect(),
            )
        } else {
            HeaderValue::from_str(&pairs.join("; "))
                .map(wreq::cookie::Cookies::Compressed)
                .unwrap_or(wreq::cookie::Cookies::Empty)
        }
    }
}

/// A connection pool and cookie jar that sends every request as one
/// browser. Cheap to share: clones use the same pool.
#[derive(Clone)]
pub struct Fetcher {
    client: wreq::Client,
    /// The most bytes of a body to read.
    max_body: Option<u64>,
    /// Redirects a request may follow, unless its policy says otherwise.
    max_redirects: u32,
    /// For a script's requests, where they have a priority of their own.
    script_client: Option<wreq::Client>,
    /// For images, likewise.
    image_client: Option<wreq::Client>,
    http2_headers: Arc<Vec<(HeaderName, HeaderValue)>>,
    /// Header order for a navigation's first request, and after a redirect.
    navigation_order: Arc<Vec<String>>,
    redirect_order: Arc<Vec<String>>,
    /// The order of a request with a login, if the profile has one, and
    /// of one after a redirect from a typed address.
    login_order: Arc<Vec<String>>,
    redirect_login_order: Arc<Vec<String>>,
    /// https origins (`host:port`) that answered over HTTP/1.1, so get no
    /// HTTP/2-only headers.
    http1_hosts: Arc<Mutex<HashSet<String>>>,
    jar: Arc<Jar>,
    /// Whether requests carry and keep cookies at all.
    cookies: bool,
    /// Safari sends cookies of equal path length newest first.
    newest_first: bool,
    /// Whether to offer only http/1.1 to origins known to answer with it.
    remembers_http1: bool,
    /// The headers of requests other than typing an address.
    shapes: Arc<Shapes>,
    archive: Option<Archive>,
    /// How a request is made again after its handshake failed.
    again: Arc<Again>,
    /// Origins whose requests go over HTTP/3, and the connections to them,
    /// for a profile that has HTTP/3.
    #[cfg(feature = "http3")]
    h3: Option<Arc<crate::h3::Routes>>,
    /// With a system proxy for https, the hosts it leaves direct, which
    /// alone may move to HTTP/3.
    #[cfg(feature = "http3")]
    proxied: Option<Arc<NoProxy>>,
    /// The same for http, whose system proxy may be another.
    #[cfg(feature = "http3")]
    proxied_http: Option<Arc<NoProxy>>,
    /// The profile's headers wreq adds to a typed address, which an
    /// HTTP/3 request has to be given itself.
    #[cfg(feature = "http3")]
    default_headers: Arc<HeaderMap>,
    /// Each request's limit, end to end, unless its policy has its own.
    timeout: Duration,
}

/// Where a request goes instead of wreq's TCP connections: what reaches
/// HTTP/3, and where over it.
#[cfg(feature = "http3")]
type Route = (Arc<crate::h3::Routes>, Way);

/// Where a request goes: a route already known, or the origin's HTTPS
/// records, still being looked up, which it races its TCP connection
/// against.
#[cfg(feature = "http3")]
enum Way {
    Go(crate::h3::Route),
    Lookup(Box<crate::h3::Lookup>),
}
#[cfg(not(feature = "http3"))]
type Route = std::convert::Infallible;

/// The header lines a request went out with, as the client wrote them.
type Sent = Arc<Mutex<Vec<(String, Vec<u8>)>>>;

/// What an exchange's record needs of a request and its response before
/// the body is read.
struct Record {
    started: SystemTime,
    clock: Instant,
    /// From sending to the response's head.
    wait: Duration,
    sent: Sent,
    headers: Vec<(String, Vec<u8>)>,
    reason: String,
}

impl Record {
    fn exchange(
        self,
        current: &Url,
        outgoing: &Outgoing,
        response: &Response,
        truncated: bool,
    ) -> Exchange {
        Exchange {
            started: self.started,
            url: current.to_string(),
            method: outgoing.method.clone(),
            // The proxy's login, never sent to the site, and the site's
            // own Authorization stay out of an archive. Its cookies and
            // the bodies of the forms sent go in, as docs/design/archive.md
            // says, so the file is the owner's alone.
            request_headers: std::mem::take(
                &mut *self.sent.lock().unwrap_or_else(|e| e.into_inner()),
            )
            .into_iter()
            .filter(|(k, _)| {
                !k.eq_ignore_ascii_case("proxy-authorization")
                    && !k.eq_ignore_ascii_case("authorization")
            })
            .collect(),
            request_body: outgoing.body.clone(),
            version: response.version,
            status: response.status,
            reason: self.reason,
            response_headers: self.headers,
            body: response.body.clone(),
            truncated,
            wait: self.wait,
            receive: self.clock.elapsed().saturating_sub(self.wait),
        }
    }
}

/// wreq's header ordering for one request, writing down each line as the
/// client emits it: the request's headers after the profile's defaults,
/// the jar's Cookie, Host and Content-Length are all in. wreq calls
/// `call_visit` as it writes an HTTP/1.1 head, and `call` before it encodes
/// an HTTP/2 HEADERS frame (whose names are lowercase, and whose
/// pseudo-headers aren't in the map).
struct Recorder {
    order: OrigHeaderMap,
    sent: Sent,
}

impl OnPreserveHeaderCallback for Recorder {
    fn call(&self, headers: &mut HeaderMap) {
        self.order.call(headers);
        let lines = headers
            .iter()
            .map(|(k, v)| (k.as_str().to_string(), v.as_bytes().to_vec()))
            .collect();
        *self.sent.lock().unwrap_or_else(|e| e.into_inner()) = lines;
    }

    fn call_visit(
        &self,
        headers: &mut HeaderMap,
        dst: &mut dyn FnMut(&dyn AsRef<[u8]>, &HeaderValue),
    ) {
        let mut lines = Vec::with_capacity(headers.len());
        self.order.call_visit(headers, &mut |name, value| {
            lines.push((
                String::from_utf8_lossy(name.as_ref()).into_owned(),
                value.as_bytes().to_vec(),
            ));
            dst(name, value);
        });
        *self.sent.lock().unwrap_or_else(|e| e.into_inner()) = lines;
    }
}

/// Sends `request` with its headers in `order`, writing down the lines it
/// went out with in `sent`, if given.
#[cfg(feature = "http3")]
async fn dispatch(
    request: wreq::RequestBuilder,
    order: OrigHeaderMap,
    sent: Option<&Sent>,
    view: Option<JarView>,
) -> Result<wreq::Response, FetchError> {
    let request = match view {
        Some(view) => request.cookie_provider(Arc::new(view)),
        None => request,
    };
    Ok(send_raw(request, order, sent).await?)
}

/// `dispatch` once its cookies are on, with wreq's own error.
async fn send_raw(
    request: wreq::RequestBuilder,
    order: OrigHeaderMap,
    sent: Option<&Sent>,
) -> Result<wreq::Response, wreq::Error> {
    let Some(sent) = sent else {
        return request.orig_headers(order).send().await;
    };
    // The hook goes in the request's extensions, where wreq's own ordering
    // would otherwise go; the client has no default order to put back in
    // its place (see Profile::emulation).
    let (client, request) = request.build_split();
    let mut request = request?;
    let mut carrier = http::Request::new(());
    wreq_proto::ext::on_preserve_header(
        &mut carrier,
        Recorder {
            order,
            sent: sent.clone(),
        },
    );
    request
        .extensions_mut()
        .extend(carrier.into_parts().0.extensions);
    client.execute(request).await
}

/// How a request is made again after its handshake failed, from the
/// profile (`Tls::handshake_attempts` and
/// `Tls::retry_without_certificate_compression`).
#[derive(Clone)]
struct Again {
    /// The most connections a request makes, the first included.
    attempts: usize,
    /// The TLS options of each connection after a failed one, if they
    /// aren't the profile's own.
    tls: Option<wreq::tls::TlsOptions>,
    /// Whether a failed connection from an HTTPS record goes on to the
    /// next one (PrepareConnInfoForRetry). With Happy Eyeballs
    /// (`[http3] happy_eyeballs`), Firefox 161 resolves the records within
    /// the connection attempt, and a failed one is only made again, on
    /// the same route, when it was reset or closed (#436).
    #[cfg(feature = "http3")]
    records: bool,
}

/// `dispatch`, made again as Firefox makes a transaction again
/// (nsHttpTransaction::Restart) when its connection was reset or closed
/// during the TLS handshake (NS_ERROR_NET_RESET), up to `attempts`
/// connections, nothing having been sent. A handshake the server failed
/// with an alert isn't: with security.tls.version.fallback-limit at TLS
/// 1.3, nsNSSIOLayer has no version to fall back to. `retry` says the
/// first connection is already one made again.
async fn dispatch_again(
    mut request: wreq::RequestBuilder,
    order: OrigHeaderMap,
    sent: Option<&Sent>,
    view: Option<JarView>,
    again: &Again,
    mut retry: bool,
    attempts: usize,
) -> Result<wreq::Response, FetchError> {
    let mut left = attempts.max(1);
    loop {
        left -= 1;
        let next = (left > 0).then(|| request.try_clone()).flatten();
        match (
            send_once(request, &order, sent, &view, again, retry).await,
            next,
        ) {
            (Err(e), Some(next)) if handshake_broke(&e) => {
                request = next;
                retry = true;
            }
            (done, _) => return Ok(done?),
        }
    }
}

/// Whether a connection got as far as its TLS handshake before it failed:
/// one the server refused, or that timed out, never did.
#[cfg(feature = "http3")]
fn reached(error: &wreq::Error) -> bool {
    handshake_broke(error) || error.is_tls() || caused_by_tls(error)
}

/// One go of `request`, with IS_RETRY's TLS options if it's a `retry`.
async fn send_once(
    request: wreq::RequestBuilder,
    order: &OrigHeaderMap,
    sent: Option<&Sent>,
    view: &Option<JarView>,
    again: &Again,
    retry: bool,
) -> Result<wreq::Response, wreq::Error> {
    let sending = match (&again.tls, retry) {
        (Some(tls), true) => request.tls_options(tls.clone()),
        _ => request,
    };
    let sending = match view {
        Some(view) => sending.cookie_provider(Arc::new(view.clone())),
        None => sending,
    };
    send_raw(sending, order.clone(), sent).await
}

/// Whether a connection broke during its TLS handshake: reset, or closed
/// before the server's hello, as nsNSSIOLayer sees PR_CONNECT_RESET_ERROR
/// or PR_END_OF_FILE_ERROR. A connection refused never got that far.
fn handshake_broke(error: &wreq::Error) -> bool {
    use std::io::ErrorKind;
    if !error.is_connect() {
        return false;
    }
    let mut source: Option<&(dyn std::error::Error + 'static)> = Some(error);
    while let Some(e) = source {
        if let Some(io) = e.downcast_ref::<std::io::Error>() {
            return matches!(
                io.kind(),
                ErrorKind::ConnectionReset
                    | ErrorKind::ConnectionAborted
                    | ErrorKind::UnexpectedEof
                    | ErrorKind::BrokenPipe
            );
        }
        if let Some(tls) = e.downcast_ref::<btls::ssl::Error>() {
            match tls.io_error() {
                Some(io) => {
                    return matches!(
                        io.kind(),
                        ErrorKind::ConnectionReset
                            | ErrorKind::ConnectionAborted
                            | ErrorKind::UnexpectedEof
                            | ErrorKind::BrokenPipe
                    );
                }
                None => return tls.code() == btls::ssl::ErrorCode::SYSCALL,
            }
        }
        source = e.source();
    }
    false
}

/// A profile's captured shapes, and its name to say which is missing.
struct Shapes {
    profile: String,
    link: Option<Shape>,
    form: Option<Shape>,
    fetch: Option<Shape>,
    fetch_without_body: Option<Shape>,
    image: Option<Shape>,
    after_form_redirect: Option<Shape>,
    form_resent: Option<Shape>,
}

#[derive(Debug, Clone)]
pub struct Response {
    /// The final URL, after redirects.
    pub url: String,
    pub status: u16,
    /// "HTTP/1.1", "HTTP/2" and so on, "browser" for a page Chrome
    /// rendered, or "file" for one the shell read from a file.
    pub version: &'static str,
    /// In the order received. Names are lowercase.
    pub headers: Vec<(String, String)>,
    /// Decompressed, not decoded.
    pub body: Bytes,
    /// For a page Chrome rendered, how each of its request's steps went;
    /// empty for any other.
    pub steps: Arc<[Outcome]>,
}

impl Response {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }

    /// The body as text, in the encoding a browser would pick: borrowed
    /// from the body when that's UTF-8 already.
    pub fn text(&self) -> std::borrow::Cow<'_, str> {
        decode(&self.body, self.header("content-type"))
    }

    /// The encoding `text` decodes the body with, by name.
    pub fn encoding(&self) -> &'static str {
        crate::decode::encoding_name(&self.body, self.header("content-type"))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FetchErrorKind {
    /// The options were wrong: a bad URL, proxy, header or profile.
    Invalid,
    Timeout,
    /// DNS, TCP, or the proxy refusing the connection.
    Connect,
    Tls,
    TooManyRedirects,
    /// The connection broke while reading the response.
    Body,
    /// The body was larger than the limit.
    TooLarge,
    /// A browser request's step failed, and its `on_error` said to fail
    /// the request. Not retried: steps may have done something (sent a
    /// form) a retry would do twice.
    Step,
    Other,
}

#[derive(Debug, Clone)]
pub struct FetchError {
    pub kind: FetchErrorKind,
    pub message: String,
    /// For a browser request whose steps failed, how each went, up to the
    /// one that failed them; empty for any other error.
    pub steps: Arc<[Outcome]>,
}

impl FetchError {
    pub fn new(kind: FetchErrorKind, message: impl Into<String>) -> FetchError {
        FetchError {
            kind,
            message: message.into(),
            steps: Arc::default(),
        }
    }
}

impl fmt::Display for FetchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for FetchError {}

impl FetchError {
    pub(crate) fn invalid(message: impl Into<String>) -> FetchError {
        FetchError {
            kind: FetchErrorKind::Invalid,
            message: message.into(),
            steps: Default::default(),
        }
    }

    /// Whether the proxy, not the site, made the request fail: no
    /// connection to the proxy, or a tunnel the proxy wanted a login for
    /// or broke off. A tunnel it refused ("unsuccessful") isn't: that's a
    /// 502, 503 or 504 when it couldn't reach the site, and the client
    /// keeps no status to tell those from a refusal of its own. Nor is a
    /// timeout, which looks the same whether the proxy or the site was
    /// slow, nor a TLS error with the site through an open tunnel.
    // Known limit: nor a plain-HTTP request the proxy closed the connection
    // on before answering. That error reads the same as a kept-alive
    // connection the proxy let go of while idle, and blaming the proxy
    // for it would bench healthy ones; through a tunnel it's caught.
    // Known limit: read from the error's text, as the client's tunnel errors
    // aren't public; a wreq upgrade that rewords them needs this checked
    // (the proxy tests in tests/proxies.rs would fail).
    pub fn proxy_at_fault(&self) -> bool {
        self.message.contains("(ProxyConnect)")
            && !self.message.contains("tunnel error: unsuccessful")
            && self.kind != FetchErrorKind::Timeout
    }
}

impl From<wreq::Error> for FetchError {
    fn from(e: wreq::Error) -> FetchError {
        let kind = if e.is_timeout() {
            FetchErrorKind::Timeout
        } else if e.is_tls() || caused_by_tls(&e) {
            FetchErrorKind::Tls
        } else if e.is_connect() || e.is_proxy_connect() {
            FetchErrorKind::Connect
        } else if e.is_redirect() {
            FetchErrorKind::TooManyRedirects
        } else if e.is_body() || e.is_decode() || e.is_connection_reset() {
            FetchErrorKind::Body
        } else if e.is_builder() {
            FetchErrorKind::Invalid
        } else {
            FetchErrorKind::Other
        };
        // wreq's Display stops at the outermost error; the cause is what
        // tells a user why ("connection refused", "certificate expired").
        let mut message = e.to_string();
        let mut source = std::error::Error::source(&e);
        while let Some(s) = source {
            message.push_str(": ");
            message.push_str(&s.to_string());
            source = s.source();
        }
        FetchError::new(kind, message)
    }
}

/// wreq reports a failed handshake (a bad certificate, a protocol
/// mismatch) as a connect error; the BoringSSL error is further down the
/// chain.
fn caused_by_tls(e: &wreq::Error) -> bool {
    let mut source = std::error::Error::source(e);
    while let Some(s) = source {
        if s.is::<btls::ssl::Error>() || s.is::<btls::error::ErrorStack>() {
            return true;
        }
        source = s.source();
    }
    false
}

/// What one request of a navigation gave.
#[derive(Debug)]
pub enum Hop {
    Done(Response),
    /// A redirect, to this absolute URL, and the request to make there;
    /// with the Set-Cookie values it carried, already in the jar.
    Redirect(String, Outgoing, Vec<String>),
}

/// What kind of request this is, which decides what the browser sends
/// with it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Kind {
    /// A navigation: typing the address, or, with a referer, following a
    /// link from that page.
    #[default]
    Navigate,
    /// Submitting a form on the referer page.
    Form,
    /// The referer page's own script sending a request with `fetch()`.
    Fetch,
    /// An image the referer page shows, as an `<img>` loads it.
    Image,
}

impl Kind {
    /// "navigate", "form", "fetch" or "image", as a checkpoint saves it.
    pub fn as_str(self) -> &'static str {
        match self {
            Kind::Navigate => "navigate",
            Kind::Form => "form",
            Kind::Fetch => "fetch",
            Kind::Image => "image",
        }
    }

    pub fn parse(s: &str) -> Option<Kind> {
        match s {
            "navigate" => Some(Kind::Navigate),
            "form" => Some(Kind::Form),
            "fetch" => Some(Kind::Fetch),
            "image" => Some(Kind::Image),
            _ => None,
        }
    }
}

/// How a request's target relates to the page it comes from, as
/// Sec-Fetch-Site says it; ordered from closest to furthest.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
enum Relation {
    #[default]
    SameOrigin,
    SameSite,
    CrossSite,
}

impl Relation {
    fn between(from: &Url, to: &Url) -> Relation {
        if from.origin() == to.origin() {
            Relation::SameOrigin
        } else if from.scheme() == to.scheme() && site(from) == site(to) {
            Relation::SameSite
        } else {
            Relation::CrossSite
        }
    }

    fn header(self) -> &'static str {
        match self {
            Relation::SameOrigin => "same-origin",
            Relation::SameSite => "same-site",
            Relation::CrossSite => "cross-site",
        }
    }
}

/// The body, or `TooLarge` as soon as it's known to be over `max` bytes:
/// from a Content-Length that says so, or while reading, which counts the
/// bytes after decompression, so a small compressed body that unpacks to
/// gigabytes is stopped too.
async fn read_at_most(url: &str, response: wreq::Response, max: u64) -> Result<Bytes, FetchError> {
    use http_body_util::BodyExt;
    let too_large = || FetchError {
        kind: FetchErrorKind::TooLarge,
        message: format!("{url}: the response is larger than the limit of {max} bytes"),
        steps: Default::default(),
    };
    let declared = response
        .headers()
        .get(wreq::header::CONTENT_LENGTH)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse::<u64>().ok());
    if declared.is_some_and(|n| n > max) {
        return Err(too_large());
    }
    // Room for the whole declared body up front. Grown as it arrives, the
    // last step copies half the body into a buffer the size of all of it,
    // so both are held at once, and the macOS allocator now and then keeps
    // the old one resident after it's freed: a 32 MiB body took 72 MiB
    // at its peak. Known limit: a body of no declared length
    // (chunked) still grows that way. The length is the server's word, so
    // the room is asked for, not insisted on: a limit set high and a
    // length nobody could hold leave the body to grow as it comes instead
    // of ending the process.
    let room = declared.map_or(0, |n| usize::try_from(n).unwrap_or(0));
    let mut body = Vec::new();
    let _ = body.try_reserve_exact(room);
    let mut stream = wreq::Body::from(response);
    while let Some(frame) = stream.frame().await {
        let Ok(chunk) = frame?.into_data() else {
            continue; // trailers
        };
        if body.len() as u64 + chunk.len() as u64 > max {
            return Err(too_large());
        }
        body.extend_from_slice(&chunk);
    }
    Ok(body.into())
}

/// From an https page to an http URL, where browsers send no Referer.
fn downgrade(from: &Url, to: &Url) -> bool {
    from.scheme() == "https" && to.scheme() == "http"
}

/// The registrable domain (`example.co.uk` for `www.example.co.uk`), or the
/// host itself for an IP address or a name with no public suffix.
fn site(url: &Url) -> String {
    let host = url.host_str().unwrap_or_default().to_ascii_lowercase();
    if url
        .host()
        .is_some_and(|h| !matches!(h, url::Host::Domain(_)))
    {
        return host;
    }
    psl::domain_str(&host).map_or_else(|| host.clone(), str::to_string)
}

/// How a request is handled beyond what goes on the wire: decided on the
/// client, or a header where the browser puts it. The default is the
/// fetcher's own: its timeout and redirect limit, and no login.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Policy {
    /// The limit for each request, from connecting to the last byte, in
    /// place of the fetcher's, longer or shorter. Each redirect is a
    /// request of its own.
    #[serde(with = "seconds")]
    pub timeout: Option<Duration>,
    /// Redirects to follow before failing with `TooManyRedirects`, in
    /// place of the fetcher's.
    pub max_redirects: Option<u32>,
    /// Answer with a redirect itself rather than follow it.
    pub dont_redirect: bool,
    pub auth: Option<Auth>,
}

/// A timeout as seconds in JSON, which a person reading a checkpoint or a
/// queue can make sense of.
mod seconds {
    use std::time::Duration;

    use serde::{Deserialize, Deserializer, Serializer, de::Error};

    pub fn serialize<S: Serializer>(t: &Option<Duration>, s: S) -> Result<S::Ok, S::Error> {
        match t {
            Some(t) => s.serialize_f64(t.as_secs_f64()),
            None => s.serialize_none(),
        }
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Duration>, D::Error> {
        Option::<f64>::deserialize(d)?
            .map(|s| Duration::try_from_secs_f64(s).map_err(D::Error::custom))
            .transpose()
    }
}

/// A login sent as HTTP Basic (RFC 7617), up front.
#[derive(Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Auth {
    pub user: String,
    pub password: String,
    /// The domain it goes to, with its subdomains, as Scrapy's
    /// `http_auth_domain` names one: on every redirect hop there, and
    /// nowhere else. None sends it to the request's first origin only, as
    /// a browser drops a page's Authorization when a redirect leaves it.
    pub domain: Option<String>,
    /// Read back from a checkpoint or a shared queue, which keep no
    /// password: a resume looks for it among the crawl's logins.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub hidden: bool,
}

impl fmt::Debug for Auth {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Auth")
            .field("user", &self.user)
            .field("password", &"***")
            .field("domain", &self.domain)
            .finish()
    }
}

impl Auth {
    pub fn new(
        user: impl Into<String>,
        password: impl Into<String>,
        domain: Option<String>,
    ) -> Auth {
        Auth {
            user: user.into(),
            password: password.into(),
            domain,
            hidden: false,
        }
    }

    /// The Authorization header's value: the pair as UTF-8, in base64.
    pub fn header(&self) -> String {
        let pair = format!("{}:{}", self.user, self.password);
        format!("Basic {}", data_encoding::BASE64.encode(pair.as_bytes()))
    }

    /// Whether the login goes with a request to `url`, when the request
    /// started at the origin `started` (None for its first hop), and
    /// `left` says whether a redirect has taken it to another origin. One
    /// for a domain goes to it and its subdomains, but not over plain HTTP
    /// once the request started over HTTPS; one without, only to the
    /// origin the request started at, and not again once it has left it.
    pub fn applies(&self, url: &Url, started: Option<&str>, left: bool) -> bool {
        let Some(domain) = &self.domain else {
            return !left;
        };
        let bare = |h: &str| {
            h.trim_end_matches('.')
                .trim_start_matches('[')
                .trim_end_matches(']')
                .to_ascii_lowercase()
        };
        let domain = url::Host::parse(domain.trim_end_matches('.'))
            .map_or_else(|_| bare(domain), |h| bare(&h.to_string()));
        let host = bare(url.host_str().unwrap_or_default());
        let downgrade =
            url.scheme() == "http" && started.is_some_and(|s| s.starts_with("https://"));
        (host == domain || host.ends_with(&format!(".{domain}"))) && !downgrade
    }
}

/// `domain` as a login's domain (Scrapy's `http_auth_domain`): a bare host
/// name or IP address, lowercased, a leading or trailing dot dropped. One
/// with a scheme, a port, a path or a login would never match a host, and
/// the login would silently go nowhere; a public suffix (`com`, `co.uk`)
/// would send it to every site under it. Both are errors.
pub fn auth_domain(domain: &str) -> Result<String, String> {
    let d = domain
        .trim()
        .trim_matches('.')
        .trim_start_matches('[')
        .trim_end_matches(']')
        .to_ascii_lowercase();
    if d.is_empty() {
        return Err("a login's domain can't be empty".into());
    }
    if d.contains("://") || d.contains(['/', '?', '#', '@', ' ']) {
        return Err(format!(
            "a login's domain is a host name, without a scheme, path or login: not {domain:?}"
        ));
    }
    if let Ok(ip) = d.parse::<std::net::IpAddr>() {
        return Ok(ip.to_string());
    }
    if d.contains(':') {
        return Err(format!(
            "a login's domain is a host name, without a port: not {domain:?}; it goes to every \
             port there"
        ));
    }
    let host = match url::Host::parse(&d) {
        Ok(url::Host::Domain(host)) => host,
        Ok(other) => return Ok(other.to_string()),
        Err(_) => return Err(format!("{domain:?} isn't a host name")),
    };
    if psl::suffix(host.as_bytes()).is_some_and(|s| s.is_known() && s.as_bytes() == host.as_bytes())
    {
        return Err(format!(
            "{domain:?} is a public suffix: a login for it would go to every site under it"
        ));
    }
    Ok(host)
}

/// A request beyond typing an address: its method, body and kind, the
/// page it comes from, and how it's handled.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outgoing {
    pub method: String,
    pub kind: Kind,
    pub body: Option<Vec<u8>>,
    /// The body's Content-Type.
    pub content_type: Option<String>,
    /// The page the request comes from. A form or a script without one
    /// comes from the root of the target's own origin.
    pub referer: Option<String>,
    /// The GET a form's submission turned into when redirected.
    after_form: bool,
    /// How far from the referer the redirects so far have led.
    furthest: Relation,
    /// Repeated, body and all, to another origin by a 307 or 308: browsers
    /// then send `Origin: null`.
    tainted: bool,
    /// The origin of the first URL, once a redirect has moved on from it.
    started: Option<String>,
    /// A redirect has taken it to another origin: Authorization stays
    /// behind from then on, even if a later one leads back.
    left: bool,
    /// Its timeout, redirect limit and login, kept across redirects.
    pub policy: Policy,
}

impl Default for Outgoing {
    fn default() -> Outgoing {
        Outgoing::navigate()
    }
}

impl Outgoing {
    /// Typing the address: what `Fetcher::get` sends.
    pub fn navigate() -> Outgoing {
        Outgoing {
            method: "GET".into(),
            kind: Kind::Navigate,
            body: None,
            content_type: None,
            referer: None,
            after_form: false,
            furthest: Relation::SameOrigin,
            tainted: false,
            started: None,
            left: false,
            policy: Policy::default(),
        }
    }

    /// Following a link on `referer`.
    pub fn link(referer: String) -> Outgoing {
        Outgoing {
            referer: Some(referer),
            ..Outgoing::navigate()
        }
    }

    /// Submitting a form: a POST of `body`, URL-encoded unless
    /// `content_type` says otherwise.
    pub fn form(body: Vec<u8>, content_type: Option<String>, referer: Option<String>) -> Outgoing {
        Outgoing {
            method: "POST".into(),
            kind: Kind::Form,
            body: Some(body),
            content_type: Some(
                content_type.unwrap_or_else(|| "application/x-www-form-urlencoded".into()),
            ),
            referer,
            ..Outgoing::navigate()
        }
    }

    /// A script's request. A body without a type is sent as text, as
    /// `fetch()` sends a string.
    pub fn fetch(
        method: &str,
        body: Option<Vec<u8>>,
        content_type: Option<String>,
        referer: Option<String>,
    ) -> Outgoing {
        let content_type = content_type.or_else(|| {
            body.is_some()
                .then(|| "text/plain;charset=UTF-8".to_string())
        });
        Outgoing {
            method: method.to_ascii_uppercase(),
            kind: Kind::Fetch,
            body,
            content_type,
            referer,
            ..Outgoing::navigate()
        }
    }

    /// An `<img>` on `referer` loading its picture: always a GET.
    pub fn image(referer: Option<String>) -> Outgoing {
        Outgoing {
            kind: Kind::Image,
            referer,
            ..Outgoing::navigate()
        }
    }

    /// The request these parts describe, as `kind`'s constructor makes it.
    /// A navigation or an image is always a GET without a body.
    pub fn from_parts(
        method: &str,
        kind: Kind,
        body: Option<Vec<u8>>,
        content_type: Option<String>,
        referer: Option<String>,
    ) -> Outgoing {
        match kind {
            Kind::Navigate => Outgoing {
                referer,
                ..Outgoing::navigate()
            },
            Kind::Form => Outgoing {
                method: method.to_ascii_uppercase(),
                ..Outgoing::form(body.unwrap_or_default(), content_type, referer)
            },
            Kind::Fetch => Outgoing::fetch(method, body, content_type, referer),
            Kind::Image => Outgoing::image(referer),
        }
    }

    /// Repeating it can't do anything twice: not a POST or a PATCH.
    pub fn idempotent(&self) -> bool {
        !matches!(self.method.as_str(), "POST" | "PATCH")
    }

    /// What the jar needs to know of this request to `url`: whether it's
    /// cross-site to the page it comes from (or any redirect on the way),
    /// a top-level navigation, a safe method, and the top-level site.
    pub fn cookie_context(&self, url: &Url) -> cookies::Context {
        if self.typed() {
            return cookies::Context::typed(url);
        }
        let referer = self.referer_url(url);
        let relation = referer
            .as_ref()
            .map(|r| self.furthest.max(Relation::between(r, url)));
        let navigation = matches!(self.kind, Kind::Navigate | Kind::Form);
        let top = match (&referer, navigation) {
            (Some(r), false) => r,
            _ => url,
        };
        cookies::Context {
            cross_site: relation == Some(Relation::CrossSite),
            navigation,
            safe_method: matches!(self.method.as_str(), "GET" | "HEAD" | "OPTIONS" | "TRACE"),
            top_level_site: Some(cookies::site_of(top)),
        }
    }

    /// Typing an address: the headers the profile lists first.
    fn typed(&self) -> bool {
        self.kind == Kind::Navigate
            && self.referer.is_none()
            && !self.after_form
            && self.method == "GET"
            && self.body.is_none()
    }

    /// The request this one has become at `url` after the redirects in
    /// `chain`, each the status that redirected and the URL it came from,
    /// in order: what `send` works out hop by hop, for a caller that
    /// follows redirects itself and asks for each hop with `once`.
    pub fn after_redirects(
        &self,
        chain: &[(u16, String)],
        url: &str,
    ) -> Result<Outgoing, FetchError> {
        let mut outgoing = self.clone();
        for (i, (status, from)) in chain.iter().enumerate() {
            let to = chain.get(i + 1).map_or(url, |(_, next)| next.as_str());
            outgoing = outgoing.redirected(*status, &parse_url(from)?, &parse_url(to)?);
        }
        Ok(outgoing)
    }

    /// The request a `status` redirect from `from` to `to` makes of this
    /// one, as browsers follow them: 303, and 301 or 302 after a POST,
    /// turn it into a GET without a body; 307 and 308 repeat it.
    fn redirected(&self, status: u16, from: &Url, to: &Url) -> Outgoing {
        let mut next = self.clone();
        next.started = Some(
            self.started
                .clone()
                .unwrap_or_else(|| from.origin().ascii_serialization()),
        );
        // As the Fetch standard's HTTP-redirect fetch deletes it: the
        // moment a redirect crosses to another origin, and for good.
        next.left = self.left || from.origin() != to.origin();
        // A form or a script's request with no page named came from its
        // own site's root; the request the redirect makes still does.
        if next.referer.is_none() && self.kind != Kind::Navigate {
            next.referer = self.referer_url(from).map(String::from);
        }
        if (status == 303 && self.method != "HEAD")
            || (matches!(status, 301 | 302) && self.method == "POST")
        {
            next.method = "GET".into();
            next.body = None;
            next.content_type = None;
            if self.kind == Kind::Form {
                next.kind = Kind::Navigate;
                next.after_form = true;
            }
        }
        if matches!(status, 307 | 308) && next.body.is_some() && from.origin() != to.origin() {
            next.tainted = true;
        }
        if let Some(referer) = self.referer_url(from) {
            next.furthest = self.furthest.max(Relation::between(&referer, to));
        }
        next
    }

    /// The caller's headers for this hop, without what a
    /// browser drops on the way there: the body's Content-Type once a
    /// redirect has dropped the body, and Authorization once one has
    /// crossed to another origin, wherever the next ones lead. A Cookie or
    /// Proxy-Authorization the caller set goes the same way, as curl drops
    /// them: a page can't set either in a browser, so nothing says where
    /// they belong but the origin first asked for. The cookie jar's own
    /// cookies still go wherever their domains match.
    pub(crate) fn callers_headers(&self, headers: &[(String, String)]) -> Vec<(String, String)> {
        if self.started.is_none() {
            return headers.to_vec();
        }
        headers
            .iter()
            .filter(|(k, _)| {
                !(self.body.is_none() && k.eq_ignore_ascii_case("content-type"))
                    && !(self.left
                        && ["authorization", "cookie", "proxy-authorization"]
                            .iter()
                            .any(|name| k.eq_ignore_ascii_case(name)))
            })
            .cloned()
            .collect()
    }

    /// The page the request comes from, as a URL.
    fn referer_url(&self, target: &Url) -> Option<Url> {
        match &self.referer {
            Some(r) => Url::parse(r).ok(),
            None if self.kind != Kind::Navigate => {
                Url::parse(&target.origin().ascii_serialization())
                    .ok()
                    .map(|mut u| {
                        u.set_path("/");
                        u
                    })
            }
            None => None,
        }
    }
}

/// `proxy` as the client takes it, or why it can't. The client treats a
/// scheme it doesn't know as no proxy at all, which would send every
/// request out directly, so only these four get through.
pub fn check_proxy(proxy: &str) -> Result<Proxy, FetchError> {
    let scheme = proxy.split_once("://").map(|(s, _)| s.to_ascii_lowercase());
    if !matches!(
        scheme.as_deref(),
        Some("http" | "https" | "socks5" | "socks5h")
    ) {
        return Err(FetchError::invalid(format!(
            "a proxy is an http://, https://, socks5:// or socks5h:// URL, not {:?}",
            masked(proxy)
        )));
    }
    let rest = proxy.split_once("://").map_or(proxy, |(_, rest)| rest);
    // A login with an unencoded / ? # or @ in it moves where the client
    // thinks the host starts, and it would quietly go somewhere else.
    if let Some((login, _)) = rest.rsplit_once('@')
        && login.contains(['/', '?', '#', '@', ' ', '[', ']'])
    {
        return Err(FetchError::invalid(format!(
            "the login in the proxy {} has characters the URL can't hold as they are: \
             percent-encode the username and password (/ as %2F, ? as %3F, # as %23, \
             @ as %40, a space as %20)",
            masked(proxy)
        )));
    }
    // And the host and port have to be the ones written, read back.
    let authority = rest.rsplit_once('@').map_or(rest, |(_, a)| a);
    let authority = authority.split(['/', '?', '#']).next().unwrap_or_default();
    let (host, port) = match authority.strip_prefix('[') {
        Some(v6) => match v6.split_once(']') {
            Some((h, p)) => (format!("[{h}]"), p.strip_prefix(':')),
            None => (authority.to_string(), None),
        },
        None => match authority.rsplit_once(':') {
            Some((h, p)) => (h.to_string(), Some(p)),
            None => (authority.to_string(), None),
        },
    };
    let read = Url::parse(proxy).ok();
    let same = read.as_ref().is_some_and(|u| {
        u.host_str().is_some_and(|h| h.eq_ignore_ascii_case(&host))
            && port.is_none_or(|p| p.parse::<u16>().ok() == u.port_or_known_default())
    });
    if !same {
        return Err(FetchError::invalid(format!(
            "the proxy {} doesn't read back as the host and port written; if it has a \
             login, percent-encode the username and password",
            masked(proxy)
        )));
    }
    Proxy::all(proxy).map_err(|e| FetchError::invalid(format!("{}: {e}", masked(proxy))))
}

/// The CAs in a PEM file, as a trust store, or why they can't be one. A
/// file without a certificate in it is an error: an empty store would
/// refuse every site, and say only that each certificate is untrusted.
fn ca_store(pem: &[u8]) -> Result<wreq::tls::trust::CertStore, FetchError> {
    let bad = |why: String| FetchError::invalid(format!("the CA certificates: {why}"));
    match btls::x509::X509::stack_from_pem(pem) {
        Ok(certs) if !certs.is_empty() => {}
        Ok(_) => return Err(bad("no PEM certificate in them".into())),
        Err(e) => return Err(bad(e.to_string())),
    }
    wreq::tls::trust::CertStore::from_pem_stack(pem).map_err(|e| bad(e.to_string()))
}

/// `proxy` with any login in it hidden, for logs: `http://***@host:port`.
/// Everything up to the last `@` goes, so a password with an unencoded
/// `/`, `?`, `#` or `@` in it is hidden whole.
pub fn masked(proxy: &str) -> String {
    let (scheme, rest) = proxy.split_once("://").unwrap_or(("", proxy));
    match rest.rfind('@') {
        Some(at) if scheme.is_empty() => format!("***@{}", &rest[at + 1..]),
        Some(at) => format!("{scheme}://***@{}", &rest[at + 1..]),
        None => proxy.to_string(),
    }
}

/// Chrome follows at most 20 redirects.
pub const MAX_REDIRECTS: u32 = 20;

/// Whether the caller's headers carry a login.
fn has_login(caller: &[(&str, HeaderName, HeaderValue)]) -> bool {
    caller
        .iter()
        .any(|(_, n, _)| n == http::header::AUTHORIZATION)
}

/// `names` as the request's header order: those `first` lists, in its
/// order, then the rest in theirs.
fn ordered(names: &[String], first: &[String]) -> OrigHeaderMap {
    let mut order = OrigHeaderMap::new();
    let listed = |n: &str| first.iter().any(|f| f.eq_ignore_ascii_case(n));
    for f in first {
        if let Some(n) = names.iter().find(|n| n.eq_ignore_ascii_case(f)) {
            order.insert(n.clone());
        }
    }
    for n in names.iter().filter(|n| !listed(n)) {
        order.insert(n.clone());
    }
    order
}

/// What a request's connection is doing, for [`telling_connects`]: a new
/// one being made (DNS, TCP, a proxy's tunnel, TLS), made, or failed. A
/// request on a connection already open goes out as it's sent, and is
/// told nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Connect {
    Started,
    Ready(Instant),
    Failed,
}

/// Who hears of the connections the requests in a future make.
pub(crate) type ConnectTold = Arc<dyn Fn(Connect) + Send + Sync>;

tokio::task_local! {
    static TOLD: ConnectTold;
}

#[cfg(feature = "http3")]
tokio::task_local! {
    /// Set for a request racing an HTTP/3 connection with Chrome's rules:
    /// how far its TCP connection has got, [`RACING`] or [`RACED`].
    static RACE: Arc<std::sync::atomic::AtomicU8>;
}

/// A racing request's TCP connection is being made.
#[cfg(feature = "http3")]
const RACING: u8 = 1;
/// It's made: the request goes over it.
#[cfg(feature = "http3")]
const RACED: u8 = 2;

/// Runs `future` with `tell` hearing of each new connection its requests
/// open: when one starts and when it's made, which is when the request's
/// bytes go out. A crawl spaces its requests to a site by that, not by
/// when it handed them out: a request waiting 400 ms for a TLS handshake
/// leaves 400 ms later than it was handed out, and the next one, on a
/// connection already open, would reach the site that much sooner.
pub(crate) async fn telling_connects<F: std::future::Future>(
    tell: ConnectTold,
    future: F,
) -> F::Output {
    // Connections still being made when the request is done (the pool
    // found it an idle one and goes on making this one in the background)
    // are told as failed now, and nothing of them after: no request of
    // this scope rides them, and a background handshake that hangs would
    // otherwise hold the host for good.
    struct Scope(Arc<std::sync::Mutex<Option<usize>>>, ConnectTold);
    impl Drop for Scope {
        fn drop(&mut self) {
            let open = self.0.lock().unwrap().take().unwrap_or(0);
            for _ in 0..open {
                (self.1)(Connect::Failed);
            }
        }
    }
    let open = Arc::new(std::sync::Mutex::new(Some(0usize)));
    let scope = Scope(open.clone(), tell.clone());
    let gated: ConnectTold = Arc::new(move |c| {
        let mut open = open.lock().unwrap();
        let Some(n) = open.as_mut() else { return };
        match c {
            Connect::Started => *n += 1,
            _ => *n = n.saturating_sub(1),
        }
        drop(open);
        tell(c);
    });
    let out = TOLD.scope(gated, future).await;
    drop(scope);
    out
}

/// The connector layer that tells [`telling_connects`]'s listener.
#[derive(Clone, Copy)]
struct Told;

impl<S> tower::Layer<S> for Told {
    type Service = TellingConnector<S>;
    fn layer(&self, inner: S) -> TellingConnector<S> {
        TellingConnector(inner)
    }
}

#[derive(Clone)]
struct TellingConnector<S>(S);

/// Says the connection failed if it's dropped before it's made, so a
/// listener counting connections being made never counts one for good.
struct Telling(Option<ConnectTold>);

impl Drop for Telling {
    fn drop(&mut self) {
        if let Some(tell) = self.0.take() {
            tell(Connect::Failed);
        }
    }
}

impl<S, R> tower::Service<R> for TellingConnector<S>
where
    S: tower::Service<R>,
    S::Future: Send + 'static,
    S::Response: Send + 'static,
    S::Error: Send + 'static + From<tokio::task::JoinError>,
{
    type Response = S::Response;
    type Error = S::Error;
    type Future =
        std::pin::Pin<Box<dyn std::future::Future<Output = Result<S::Response, S::Error>> + Send>>;

    fn poll_ready(
        &mut self,
        cx: &mut std::task::Context<'_>,
    ) -> std::task::Poll<Result<(), S::Error>> {
        self.0.poll_ready(cx)
    }

    fn call(&mut self, request: R) -> Self::Future {
        // Told when asked for inside `telling_connects`. The pool races
        // its checkout against this connect: if an idle connection wins,
        // this one goes on in the background, and the scope, done with
        // its request by then, has taken it as failed and hears nothing
        // more of it (see `telling_connects`).
        let tell = TOLD.try_with(Arc::clone).ok();
        if let Some(tell) = &tell {
            tell(Connect::Started);
        }
        let mut telling = Telling(tell);
        let connecting = self.0.call(request);
        #[cfg(feature = "http3")]
        if let Ok(race) = RACE.try_with(Arc::clone) {
            use std::sync::atomic::Ordering;
            race.store(RACING, Ordering::Relaxed);
            // Made to the end even if HTTP/3 wins and the request is
            // dropped.
            let connecting = tokio::spawn(connecting);
            return Box::pin(async move {
                let made = connecting.await.map_err(S::Error::from).and_then(|m| m);
                if made.is_ok() {
                    race.store(RACED, Ordering::Relaxed);
                }
                if let Some(tell) = telling.0.take() {
                    tell(match &made {
                        Ok(_) => Connect::Ready(Instant::now()),
                        Err(_) => Connect::Failed,
                    });
                }
                made
            });
        }
        Box::pin(async move {
            let made = connecting.await;
            if let Some(tell) = telling.0.take() {
                tell(match &made {
                    Ok(_) => Connect::Ready(Instant::now()),
                    Err(_) => Connect::Failed,
                });
            }
            made
        })
    }
}

/// The system's resolver, as wreq's own (getaddrinfo), but with the
/// addresses `FetchOptions::resolve` gives. A given address's port is
/// used only where the URL (or the route a request connects to) names
/// none.
struct Resolver {
    hosts: Arc<HashMap<String, Vec<std::net::SocketAddr>>>,
    /// Firefox's host cache, shared with the HTTPS records' canonical-name
    /// check, for a Firefox profile that moves to HTTP/3.
    #[cfg(feature = "http3")]
    cache: Option<Arc<crate::https_rr::HostCache>>,
}

impl wreq::dns::Resolve for Resolver {
    fn resolve(&self, name: wreq::dns::Name) -> wreq::dns::Resolving {
        if let Some(given) = self.hosts.get(name.as_str()) {
            let addrs = given.clone();
            return Box::pin(async move { Ok(Box::new(addrs.into_iter()) as wreq::dns::Addrs) });
        }
        #[cfg(feature = "http3")]
        if let Some(cache) = self.cache.clone() {
            return Box::pin(async move {
                let found = cache.lookup(name.as_str()).await.ok_or_else(|| {
                    std::io::Error::new(
                        std::io::ErrorKind::NotFound,
                        format!("failed to look up address for {}", name.as_str()),
                    )
                })?;
                let addrs: Vec<_> = found
                    .ips
                    .iter()
                    .map(|ip| std::net::SocketAddr::new(*ip, 0))
                    .collect();
                Ok(Box::new(addrs.into_iter()) as wreq::dns::Addrs)
            });
        }
        wreq::dns::GaiResolver::default().resolve(name)
    }
}

impl Fetcher {
    pub fn new(options: FetchOptions) -> Result<Fetcher, FetchError> {
        Fetcher::made_with(options, Arc::new(Jar::new()))
    }

    /// A Fetcher with `options` that keeps its cookies in `other`'s jar:
    /// the same visitor, through another proxy.
    pub fn sharing_cookies(options: FetchOptions, other: &Fetcher) -> Result<Fetcher, FetchError> {
        Fetcher::made_with(options, other.jar.clone())
    }

    /// This Fetcher, its connections and all, with its cookies in `jar`:
    /// another visitor through the same client. The jar is applied per
    /// request, so this costs a clone.
    pub fn with_jar(&self, jar: Arc<Jar>) -> Fetcher {
        Fetcher {
            jar,
            ..self.clone()
        }
    }

    /// The jar its requests carry and keep cookies in.
    pub fn jar(&self) -> &Arc<Jar> {
        &self.jar
    }

    fn made_with(options: FetchOptions, jar: Arc<Jar>) -> Result<Fetcher, FetchError> {
        let profile = &options.profile;
        let emulation = profile
            .emulation()
            .map_err(|e| FetchError::invalid(e.to_string()))?;
        let cas = options
            .ca_certificates
            .as_deref()
            .map(ca_store)
            .transpose()?;
        // The profile's browser's own roots, unless the fetch names CAs.
        let roots = profile.tls.roots;
        let extra: Vec<Vec<u8>> = options
            .extra_built_in_roots
            .iter()
            .filter(|(r, _)| *r == roots)
            .map(|(_, der)| der.clone())
            .collect();
        let bundled = match &cas {
            Some(_) => None,
            None => crate::roots::store(roots, &extra).map_err(FetchError::invalid)?,
        };
        // Mozilla's distrust-after dates, for a chain to one of its roots.
        let distrust = (roots == crate::profile::Roots::Mozilla && cas.is_none())
            .then(|| Arc::new(options.extra_distrust_after.clone()));
        let mut hosts: HashMap<String, Vec<std::net::SocketAddr>> = HashMap::new();
        for (name, addr) in &options.resolve {
            hosts
                .entry(name.to_ascii_lowercase())
                .or_default()
                .push(*addr);
        }
        let hosts = Arc::new(hosts);
        // Firefox's host cache, for a Firefox profile that moves to HTTP/3,
        // where the HTTPS records' canonical-name check would otherwise
        // look each name up a second time.
        #[cfg(feature = "http3")]
        let host_cache = (options.http3
            && options.proxy.is_none()
            && profile
                .http3
                .as_ref()
                .is_some_and(|h| matches!(h.stack.as_str(), "firefox-161" | "firefox-162")))
        .then(|| Arc::new(crate::https_rr::HostCache::default()));
        let build = |emulation| -> Result<wreq::Client, FetchError> {
            let mut builder = wreq::Client::builder()
                .emulation(emulation)
                .timeout(options.timeout)
                .gzip(true)
                .brotli(true)
                .zstd(true)
                .deflate(true)
                // Redirects are followed in `send`, one request per hop, so
                // each hop gets its own cookies, header order and HTTP/2-only
                // headers.
                .redirect(redirect::Policy::none())
                // A connection the pool goes on making in the background,
                // after an idle one came free for its request, has no
                // request's timeout over it: one whose handshake never
                // answered held its socket for good. Making one gets the
                // client's timeout, and never less than the 30 s Chrome
                // gives a TLS handshake (net/socket/ssl_connect_job.cc;
                // its TCP connect may take 4 minutes). A request's own
                // longer timeout doesn't stretch its connect.
                .connect_timeout(options.timeout.max(Duration::from_secs(30)))
                .tls_cert_verification(options.verify_certificates);
            if let Some(store) = cas.as_ref().or(bundled.as_ref()) {
                builder = builder.tls_cert_store(store.clone());
            }
            if let Some(dates) = distrust.clone() {
                builder = builder
                    .tls_verify_callback(move |ok, ctx| crate::roots::verify_step(ok, ctx, &dates));
            }
            builder = builder.connector_layer(Told).dns_resolver(Resolver {
                hosts: hosts.clone(),
                #[cfg(feature = "http3")]
                cache: host_cache.clone(),
            });
            if options.proxy.is_none() && !options.system_proxy {
                builder = builder.no_proxy();
            }
            if let Some(proxy) = &options.proxy {
                builder = builder.proxy(check_proxy(proxy)?);
            }
            builder
                .build()
                .map_err(|e| FetchError::invalid(FetchError::from(e).message))
        };
        let client = build(emulation)?;
        // HTTP/2 sets a request's priority for the whole connection, so a
        // script's requests and images, which Chrome sends at lower ones,
        // go on connections of their own; the cookies are the same.
        let client_for = |shape: &Option<Shape>| -> Result<Option<wreq::Client>, FetchError> {
            match shape.as_ref().and_then(|s| s.headers_priority.as_ref()) {
                Some(priority) => Ok(Some(build(
                    profile
                        .emulation_with(Some(priority))
                        .map_err(|e| FetchError::invalid(e.to_string()))?,
                )?)),
                None => Ok(None),
            }
        };
        let script_client = client_for(&profile.fetch)?;
        let image_client = client_for(&profile.image)?;
        let http2_headers = profile
            .http2_headers
            .iter()
            .map(|(k, v)| {
                let name = HeaderName::from_bytes(k.to_ascii_lowercase().as_bytes());
                let value = HeaderValue::from_str(v);
                name.ok()
                    .zip(value.ok())
                    .ok_or_else(|| FetchError::invalid(format!("bad profile header {k}")))
            })
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Fetcher {
            client: client.clone(),
            max_body: options.max_body,
            max_redirects: options.max_redirects,
            script_client,
            image_client,
            http2_headers: Arc::new(http2_headers),
            navigation_order: Arc::new(profile.header_order(false)),
            redirect_order: Arc::new(profile.header_order(true)),
            login_order: Arc::new(profile.login_header_order.clone()),
            redirect_login_order: Arc::new(profile.redirect_login_header_order.clone()),
            http1_hosts: Arc::default(),
            jar,
            cookies: options.cookies,
            newest_first: profile.cookies_newest_first,
            remembers_http1: profile.remembers_http1,
            shapes: Arc::new(Shapes {
                profile: profile.name.clone(),
                link: profile.link.clone(),
                form: profile.form.clone(),
                fetch: profile.fetch.clone(),
                fetch_without_body: profile.fetch_without_body.clone(),
                image: profile.image.clone(),
                after_form_redirect: profile.after_form_redirect.clone(),
                form_resent: profile.form_resent.clone(),
            }),
            archive: options.archive.clone(),
            again: Arc::new(Again {
                attempts: profile.tls.handshake_attempts.into(),
                tls: profile
                    .tls
                    .retry_without_certificate_compression
                    .then(|| profile.tls_options(false))
                    .transpose()
                    .map_err(|e| FetchError::invalid(e.to_string()))?,
                #[cfg(feature = "http3")]
                records: !profile.http3.as_ref().is_some_and(|h| h.happy_eyeballs),
            }),
            // Firefox never sends QUIC through a proxy (AltSvcCache::
            // UpdateAltServiceMapping refuses h3 behind one); nor does
            // netweir, the system's included.
            #[cfg(feature = "http3")]
            h3: match profile.http3.as_ref().map(|h| h.stack.as_str()) {
                Some("firefox-161" | "firefox-162" | "chrome-157" | "safari-27")
                    if !options.http3 || options.proxy.is_some() =>
                {
                    None
                }
                Some(stack @ ("firefox-161" | "firefox-162" | "chrome-157" | "safari-27")) => {
                    let stack = match stack {
                        "chrome-157" => crate::h3::Stack::Chrome(Arc::new(profile.tls.clone())),
                        "safari-27" => {
                            // Safari's QUIC hello keeps its own extension
                            // order (`[http3] extension_order`).
                            let mut tls = profile.tls.clone();
                            if let Some(h) = &profile.http3
                                && !h.extension_order.is_empty()
                            {
                                tls.extension_order = h.extension_order.clone();
                            }
                            crate::h3::Stack::Safari(Arc::new(tls))
                        }
                        _ => crate::h3::Stack::Firefox {
                            happy_eyeballs: profile
                                .http3
                                .as_ref()
                                .is_some_and(|h| h.happy_eyeballs),
                            priority_update: stack == "firefox-162",
                        },
                    };
                    let proving = client.clone();
                    let validate: crate::h3::Validate =
                        Arc::new(move |origin, to| Box::pin(prove_h2(proving.clone(), origin, to)));
                    let ips = hosts
                        .iter()
                        .map(|(name, addrs)| (name.clone(), addrs.iter().map(|a| a.ip()).collect()))
                        .collect();
                    Some(Arc::new(crate::h3::Routes::new(
                        crate::h3::Trust::new(
                            options.verify_certificates,
                            options.ca_certificates.as_deref(),
                            roots,
                            &extra,
                            &options.extra_distrust_after,
                        )?,
                        validate,
                        Arc::new(ips),
                        (!options.https_records.is_empty())
                            .then(|| Arc::new(options.https_records.clone())),
                        stack,
                        host_cache.clone(),
                    )))
                }
                Some(other) => {
                    return Err(FetchError::invalid(format!(
                        "profile {}: unknown HTTP/3 stack {other:?}",
                        profile.name
                    )));
                }
                None => None,
            },
            #[cfg(feature = "http3")]
            proxied: (options.system_proxy && options.proxy.is_none())
                .then(|| system_proxy(true))
                .flatten()
                .map(Arc::new),
            #[cfg(feature = "http3")]
            proxied_http: (options.system_proxy && options.proxy.is_none())
                .then(|| system_proxy(false))
                .flatten()
                .map(Arc::new),
            #[cfg(feature = "http3")]
            default_headers: Arc::new(
                profile
                    .default_headers()
                    .map_err(|e| FetchError::invalid(e.to_string()))?,
            ),
            timeout: options.timeout,
        })
    }

    /// Sends requests to `origin` (`https://host[:port]`) whose top-level
    /// site is the origin's over HTTP/3 to `alternative` (`host:port`), as
    /// Firefox does once the origin's `Alt-Svc: h3="alternative"` has been
    /// proved by a connection. The Fetcher learns that from responses by
    /// itself; this is for a test that needs HTTP/3 from the first
    /// request. Each request then carries `Alt-Used`, as Firefox's do, and
    /// falls back to TCP as theirs do.
    #[cfg(feature = "http3")]
    pub fn use_http3(&self, origin: &str, alternative: &str) -> Result<(), FetchError> {
        let Some(routes) = &self.h3 else {
            return Err(FetchError::invalid(format!(
                "this Fetcher doesn't use HTTP/3: the {} profile has none, \
                 it goes through a proxy (as Firefox's never does), or http3 is off",
                self.shapes.profile
            )));
        };
        let url = parse_url(origin)?;
        if url.scheme() != "https" {
            return Err(FetchError::invalid(format!(
                "HTTP/3 is for https origins, not {origin}"
            )));
        }
        if !self.direct(&url) {
            return Err(FetchError::invalid(format!(
                "{origin} goes through the system's proxy, and Firefox never sends QUIC through one"
            )));
        }
        let (host, port) = alternative
            .rsplit_once(':')
            .and_then(|(h, p)| Some((h, p.parse::<u16>().ok()?)))
            .ok_or_else(|| {
                FetchError::invalid(format!("an alternative is host:port, not {alternative:?}"))
            })?;
        let host = if host.is_empty() {
            url.host_str().unwrap_or_default()
        } else {
            host
        };
        routes.add(
            cookies::site_of(&url),
            url.origin().ascii_serialization(),
            format!("{host}:{port}"),
        );
        Ok(())
    }

    /// Closes this Fetcher's HTTP/3 connections, once each has sent what
    /// it was sending; the next request to one of their origins opens a
    /// new one, resuming the closed one's TLS session as Firefox does.
    #[cfg(feature = "http3")]
    pub async fn close_http3(&self) {
        if let Some(routes) = &self.h3 {
            routes.close().await;
        }
    }

    /// Takes every origin's TCP connection as closed, as Safari's rules
    /// do once wreq's 90 s idle timeout has passed: for tests.
    #[cfg(feature = "http3")]
    #[doc(hidden)]
    pub fn expire_tcp(&self) {
        if let Some(routes) = &self.h3 {
            routes.expire_tcp();
        }
    }

    /// Whether requests to `url` skip the system's proxy, as they must to
    /// go over HTTP/3.
    #[cfg(feature = "http3")]
    fn direct(&self, url: &Url) -> bool {
        let proxied = match url.scheme() {
            "https" => &self.proxied,
            _ => &self.proxied_http,
        };
        proxied
            .as_ref()
            .is_none_or(|no| url.host_str().is_some_and(|host| no.contains(host)))
    }

    /// Where Chrome sends an http `url` whose host has an HTTPS record:
    /// to https, with the same port. Chrome 157 asks for the record of
    /// the https URL, port 80 becoming 443 (dns_util::
    /// GetNameForHttpsQuery), waits for it as for an https request, and
    /// any record it can read, AliasMode or ServiceMode, whatever its
    /// port, target or ALPN, fails the lookup with ERR_DNS_NAME_HTTPS_ONLY
    /// (HostResolverDnsTask::ShouldTriggerHttpToHttpsUpgrade,
    /// ExtractHttpsResults). Not through a proxy, which Chrome looks up
    /// in place of the host, with no HTTPS query
    /// (ConnectJobParamsFactory). Firefox does this only over TRR
    /// (nsHttpChannel::MaybeUseHTTPSRRForUpgrade), and whether Safari
    /// does isn't known.
    #[cfg(feature = "http3")]
    async fn https_only(&self, url: &Url, outgoing: &Outgoing) -> Option<Url> {
        let routes = self.h3.as_ref().filter(|r| r.alt_svc_first())?;
        if url.scheme() != "http" || !self.direct(url) {
            return None;
        }
        let mut https = url.clone();
        https.set_scheme("https").ok()?;
        let lookup = routes.lookup(&partition(outgoing, url), &https)?;
        lookup.has_records().await.then_some(https)
    }

    /// Where `outgoing` to `url` goes over HTTP/3, if it does.
    fn route(&self, url: &Url, outgoing: &Outgoing) -> Option<Route> {
        #[cfg(feature = "http3")]
        if let Some(routes) = &self.h3
            && self.direct(url)
        {
            let partition = partition(outgoing, url);
            if url.scheme() != "https" {
                // nsHttpChannel::MaybeStartDNSPrefetch asks for an http
                // URL's HTTPS records too, under the port it names.
                let mut https = url.clone();
                let _ = https.set_scheme("https");
                let _ = https.set_port(url.port());
                drop(routes.lookup(&partition, &https));
                return None;
            }
            let origin = url.origin().ascii_serialization();
            let alternative = routes.alternative(&partition, &origin);
            if alternative.as_ref().is_some_and(|a| a.forced) {
                return alternative.map(|a| (routes.clone(), Way::Go(a)));
            }
            // Records answered before the request is on a connection
            // replace its route (nsHttpTransaction::OnHTTPSRRAvailable).
            // Chrome's TCP job waits for its Alt-Svc job, when it has one,
            // and not for its DNS_ALPN_H3 job beside it
            // (JobController::MaybeResumeMainJob).
            // shortcut: so the Alt-Svc alternative carries the request, where
            // Chrome's DNS_ALPN_H3 job to another place could still win.
            let lookup = routes.lookup(&partition, url);
            let way = match (alternative, lookup.map(|l| routes.adopted(l))) {
                (Some(a), _) if routes.alt_svc_first() => Way::Go(a),
                (_, Some(Ok(Some(record)))) => Way::Go(record),
                (None, Some(Err(lookup))) => Way::Lookup(lookup),
                (alternative, _) => Way::Go(alternative?),
            };
            // Safari keeps an origin on the TCP connection it has open.
            if let Way::Go(r) = &way
                && routes.tcp_open(&partition, &origin, r)
            {
                return None;
            }
            return Some((routes.clone(), way));
        }
        let _ = (url, outgoing);
        None
    }

    /// Takes in the HTTP/3 alternative a response offers, as Firefox's
    /// nsHttpChannel::ProcessAltService does: from an https origin, on any
    /// answer but a 421 or a 5xx.
    fn learn_alternative(&self, url: &Url, outgoing: &Outgoing, response: &wreq::Response) {
        #[cfg(feature = "http3")]
        if let Some(routes) = &self.h3
            && url.scheme() == "https"
            && self.direct(url)
        {
            routes.tcp_used(
                &partition(outgoing, url),
                url,
                response.version() != Version::HTTP_3,
            );
        }
        #[cfg(feature = "http3")]
        if let Some(routes) = &self.h3
            && url.scheme() == "https"
            && self.direct(url)
            && routes.learns_from(response.status().as_u16())
        {
            let values: Vec<&str> = response
                .headers()
                .get_all("alt-svc")
                .iter()
                .filter_map(|v| v.to_str().ok())
                .collect();
            if !values.is_empty() {
                routes.learn(&partition(outgoing, url), url, &values.join(", "));
            }
        }
        let _ = (url, outgoing, response);
    }

    /// Whether a request to `url` will go over HTTP/2: never for http://,
    /// and not for https origins that have answered over HTTP/1.1 before.
    // Known limit: the first request to an https origin without HTTP/2 still
    // carries the HTTP/2-only headers. Knowing for sure needs the ALPN result
    // before the request is written, which wreq does not expose; the fix
    // belongs in wreq (drop marked headers when the connection is HTTP/1).
    fn expects_http2(&self, url: &Uri) -> bool {
        url.scheme_str() == Some("https")
            && !https_origin(url).is_some_and(|o| {
                self.http1_hosts
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .contains(&o)
            })
    }

    /// Remembers that an https origin answered over HTTP/1.1.
    fn note_version(&self, url: &Uri, version: Version) {
        if version < Version::HTTP_2
            && let Some(origin) = https_origin(url)
        {
            self.http1_hosts
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .insert(origin);
        }
    }

    /// Adds cookies a browser holds, as if the browser's responses had
    /// set them here. One that won't go in (no domain) is left out.
    pub fn add_cookies(&self, cookies: &[netweir_browser::Cookie]) {
        for c in cookies {
            let _ = self.jar.add(c, None);
        }
    }

    /// Drops every cookie that would be sent to `host`, its parent
    /// domains' among them, as a new session would start without them.
    pub fn forget(&self, host: &str) {
        self.jar.forget(host);
    }

    /// Adds cookies as if a response from `url` to a request sent as
    /// `outgoing` had set them with these Set-Cookie values.
    pub fn add_set_cookies(&self, url: &str, outgoing: &Outgoing, values: &[String]) {
        let Ok(url) = Url::parse(url) else {
            return;
        };
        let context = outgoing.cookie_context(&url);
        for value in values {
            self.jar.set_cookie(value, &url, &context);
        }
    }

    /// What `outgoing` to `url` hands the jar: the request's own view of
    /// it, or none when this Fetcher keeps no cookies.
    fn jar_view(&self, url: &Url, outgoing: &Outgoing) -> Option<JarView> {
        self.cookies.then(|| JarView {
            jar: self.jar.clone(),
            newest_first: self.newest_first,
            context: outgoing.cookie_context(url),
        })
    }

    /// GETs `url`, following redirects like a browser's navigation does.
    /// `headers` replace the profile's header of the same name in its usual
    /// position; new names go after the profile's own, keeping the caller's
    /// capitalisation on HTTP/1.1.
    pub async fn get(
        &self,
        url: &str,
        headers: &[(String, String)],
    ) -> Result<Response, FetchError> {
        self.send(url, &Outgoing::navigate(), headers).await
    }

    /// Sends `outgoing` to `url`, following redirects as the browser
    /// would.
    pub async fn send(
        &self,
        url: &str,
        outgoing: &Outgoing,
        headers: &[(String, String)],
    ) -> Result<Response, FetchError> {
        let (mut current, mut outgoing) = (url.to_string(), outgoing.clone());
        for hop in 0..=self.redirect_limit(&outgoing) {
            match self.hop_as(&current, &outgoing, headers, hop).await? {
                Hop::Done(response) => return Ok(response),
                Hop::Redirect(next, then, _) => (current, outgoing) = (next, then),
            }
        }
        unreachable!("the last hop returns a response or an error")
    }

    /// Redirects `outgoing` may follow: its own limit, or the fetcher's.
    fn redirect_limit(&self, outgoing: &Outgoing) -> usize {
        outgoing.policy.max_redirects.unwrap_or(self.max_redirects) as usize
    }

    /// One request of a navigation: the response, or where it redirects.
    /// `hop` counts the redirects already followed, which sets the header
    /// order Chrome uses after one and, at the limit, makes another an
    /// error. A crawler that follows redirects itself, so each hop goes
    /// through its own checks, calls this instead of `get`.
    pub async fn hop(
        &self,
        url: &str,
        headers: &[(String, String)],
        hop: usize,
    ) -> Result<Hop, FetchError> {
        self.hop_as(url, &Outgoing::navigate(), headers, hop).await
    }

    /// One request and whatever answered it, a redirect included, which
    /// isn't followed: for a caller that follows redirects itself (Scrapy's
    /// redirect middleware). `hop` is the redirects followed to get here,
    /// as for `hop`.
    pub async fn once(
        &self,
        url: &str,
        outgoing: &Outgoing,
        headers: &[(String, String)],
        hop: usize,
    ) -> Result<Response, FetchError> {
        let (current, response, record) = self.request(url, outgoing, headers, hop).await?;
        let response = into_response(current.to_string(), response, self.max_body).await?;
        self.keep(record, &current, outgoing, &response, false)
            .await;
        Ok(response)
    }

    /// Hands the exchange to the archive, when there is one.
    async fn keep(
        &self,
        record: Option<Record>,
        current: &Url,
        outgoing: &Outgoing,
        response: &Response,
        truncated: bool,
    ) {
        if let (Some(archive), Some(record)) = (&self.archive, record) {
            archive
                .record(record.exchange(current, outgoing, response, truncated))
                .await;
        }
    }

    /// Sends one request, and gives the URL it went to with the answer,
    /// and, with an archive, what its record needs before the body is read.
    async fn request(
        &self,
        url: &str,
        outgoing: &Outgoing,
        headers: &[(String, String)],
        hop: usize,
    ) -> Result<(Url, wreq::Response, Option<Record>), FetchError> {
        // The whole request, route choice and record waits included, not
        // only the parts wreq and the HTTP/3 stack time: nothing before
        // the response may wait past the request's limit.
        let limit = outgoing.policy.timeout.unwrap_or(self.timeout);
        tokio::time::timeout(limit, self.request_unbounded(url, outgoing, headers, hop))
            .await
            .map_err(|_| {
                FetchError::new(
                    FetchErrorKind::Timeout,
                    format!("{url}: no answer in {}s", limit.as_secs_f64()),
                )
            })?
    }

    async fn request_unbounded(
        &self,
        url: &str,
        outgoing: &Outgoing,
        headers: &[(String, String)],
        hop: usize,
    ) -> Result<(Url, wreq::Response, Option<Record>), FetchError> {
        let parsed = Url::parse(url).ok();
        let mut headers = outgoing.callers_headers(headers);
        // The login, where it may go and the caller sent none of its own;
        // the profile lists Authorization where its browser sends it.
        if let (Some(auth), Some(u)) = (&outgoing.policy.auth, &parsed)
            && auth.applies(u, outgoing.started.as_deref(), outgoing.left)
            && !headers
                .iter()
                .any(|(k, _)| k.eq_ignore_ascii_case("authorization"))
        {
            headers.push(("Authorization".into(), auth.header()));
        }
        let headers = headers.as_slice();
        let mut caller = Vec::with_capacity(headers.len());
        for (k, v) in headers {
            let name = HeaderName::from_bytes(k.as_bytes())
                .map_err(|_| FetchError::invalid(format!("bad header name {k:?}")))?;
            let value = HeaderValue::from_str(v)
                .map_err(|_| FetchError::invalid(format!("bad value for header {k}")))?;
            caller.push((k.as_str(), name, value));
        }
        let current = parse_url(url)?;
        #[cfg(feature = "http3")]
        if let Some(https) = self.https_only(&current, outgoing).await {
            // Nothing goes over the network, so nothing goes in the archive.
            return Ok((current, internal_redirect(&https), None));
        }
        let uri: Uri = current
            .as_str()
            .parse()
            .map_err(|_| FetchError::invalid(format!("bad URL {url:?}")))?;
        let sent: Option<Sent> = self.archive.as_ref().map(|_| Sent::default());
        let view = self.jar_view(&current, outgoing);
        let route = self.route(&current, outgoing);
        let (started, clock) = (SystemTime::now(), Instant::now());
        let response = if outgoing.typed() {
            self.send_typed(
                &uri,
                &caller,
                hop > 0,
                sent.as_ref(),
                outgoing.policy.timeout,
                view,
                route,
            )
            .await?
        } else {
            self.send_shaped(
                &uri,
                &current,
                outgoing,
                &caller,
                hop > 0,
                sent.as_ref(),
                view,
                route,
            )
            .await?
        };
        let wait = clock.elapsed();
        self.note_version(&uri, response.version());
        self.learn_alternative(&current, outgoing, &response);
        // The headers byte for byte, and the server's own reason phrase.
        let record = sent.map(|sent| Record {
            started,
            clock,
            wait,
            sent,
            headers: response
                .headers()
                .iter()
                .map(|(k, v)| (k.as_str().to_string(), v.as_bytes().to_vec()))
                .collect(),
            reason: match response.extensions().get::<ReasonPhrase>() {
                Some(r) => String::from_utf8_lossy(r.as_ref()).into_owned(),
                None => response
                    .status()
                    .canonical_reason()
                    .unwrap_or_default()
                    .to_string(),
            },
        });
        Ok((current, response, record))
    }

    /// `hop` for any request.
    pub async fn hop_as(
        &self,
        url: &str,
        outgoing: &Outgoing,
        headers: &[(String, String)],
        hop: usize,
    ) -> Result<Hop, FetchError> {
        let (current, response, record) = self.request(url, outgoing, headers, hop).await?;
        let status = response.status().as_u16();
        let location = (response.status().is_redirection() && !outgoing.policy.dont_redirect)
            .then(|| response.headers().get(LOCATION))
            .flatten()
            .and_then(|l| l.to_str().ok())
            .map(str::to_string);
        let cookies = response
            .headers()
            .get_all(SET_COOKIE)
            .iter()
            .filter_map(|v| v.to_str().ok())
            .map(str::to_string)
            .collect();
        let Some(location) = location else {
            let response = into_response(current.to_string(), response, self.max_body).await?;
            self.keep(record, &current, outgoing, &response, false)
                .await;
            return Ok(Hop::Done(response));
        };
        // A redirect's body is read the same way whether or not it's
        // recorded, so the connection is reused or not alike: a short one
        // in full, which leaves the connection free for the next request,
        // and of a long or slow one only its start, the rest dropped with
        // the connection.
        let (hop_response, truncated) = drain(current.to_string(), response).await;
        self.keep(record, &current, outgoing, &hop_response, truncated)
            .await;
        let limit = self.redirect_limit(outgoing);
        if hop >= limit {
            return Err(FetchError {
                kind: FetchErrorKind::TooManyRedirects,
                message: format!("more than {limit} redirects, the last to {url}"),
                steps: Default::default(),
            });
        }
        let mut next = current
            .join(&location)
            .map_err(|_| FetchError::invalid("redirect to a bad URL".to_string()))?;
        // A login in the URL is never sent: a browser uses one only to
        // answer a 401's challenge, which Netweir doesn't, and the client
        // would send it up front. Nor kept, as the archive, the page's URL
        // and errors would then show it.
        let login = !next.username().is_empty() || next.password().is_some();
        let _ = next.set_username("");
        let _ = next.set_password(None);
        if !matches!(next.scheme(), "http" | "https") {
            return Err(FetchError::invalid(format!(
                "redirect to an unsupported URL {next}"
            )));
        }
        // The Fetch standard fails a script's redirect to a URL with a
        // login once the request has gone beyond the page's origin.
        if login
            && outgoing.kind == Kind::Fetch
            && let Some(page) = outgoing.referer_url(&current)
            && (outgoing.furthest != Relation::SameOrigin
                || page.origin() != current.origin()
                || page.origin() != next.origin())
        {
            return Err(FetchError::invalid(format!(
                "a script's request was redirected to {next} with a login in the URL, \
                 on another origin than its page's"
            )));
        }
        let then = outgoing.redirected(status, &current, &next);
        Ok(Hop::Redirect(next.into(), then, cookies))
    }

    #[allow(clippy::too_many_arguments)]
    async fn send_typed(
        &self,
        uri: &Uri,
        caller: &[(&str, HeaderName, HeaderValue)],
        redirected: bool,
        sent: Option<&Sent>,
        timeout: Option<Duration>,
        view: Option<JarView>,
        route: Option<Route>,
    ) -> Result<wreq::Response, FetchError> {
        let base = if redirected {
            &self.redirect_order
        } else {
            &self.navigation_order
        };
        let mut names: Vec<String> = base.iter().cloned().collect();
        for (raw, name, _) in caller {
            if !base.iter().any(|b| b.eq_ignore_ascii_case(name.as_str())) {
                names.push(raw.to_string());
            }
        }
        // A typed address puts a login where `headers` has it; after its
        // redirect the profile may order one otherwise.
        let order = if redirected && has_login(caller) {
            ordered(&names, &self.redirect_login_order)
        } else {
            ordered(&names, &[])
        };
        let mut request = self.client.get(uri.clone());
        if let Some(timeout) = timeout {
            request = request.timeout(timeout);
        }
        if self.remembers_http1 && uri.scheme_str() == Some("https") && !self.expects_http2(uri) {
            // As Safari does: an origin that answered over HTTP/1.1 is only
            // offered http/1.1 from then on.
            request = request.version(Version::HTTP_11);
        }
        if self.expects_http2(uri) {
            for (name, value) in self.http2_headers.iter() {
                if !caller.iter().any(|(_, n, _)| n == name) {
                    request = request.header(name.clone(), value.clone());
                }
            }
        }
        for (_, name, value) in caller {
            request = request.header(name.clone(), value.clone());
        }
        #[cfg(not(feature = "http3"))]
        let _ = route;
        #[cfg(feature = "http3")]
        if let Some(route) = route {
            let h3 = H3 {
                typed: true,
                body: None,
                timeout,
                idempotent: true,
            };
            return self.send_h3(route, request, order, sent, view, h3).await;
        }
        self.over_tcp(request, order, sent, view).await
    }

    /// Any request but typing an address: the headers of the profile's
    /// captured shape for it, with the per-request ones filled in as the
    /// browser fills them.
    #[allow(clippy::too_many_arguments)]
    async fn send_shaped(
        &self,
        uri: &Uri,
        target: &Url,
        outgoing: &Outgoing,
        caller: &[(&str, HeaderName, HeaderValue)],
        redirected: bool,
        sent: Option<&Sent>,
        view: Option<JarView>,
        route: Option<Route>,
    ) -> Result<wreq::Response, FetchError> {
        let shapes = &self.shapes;
        let (shape, what, without) = match outgoing.kind {
            Kind::Form if redirected && shapes.form_resent.is_some() => (
                &shapes.form_resent,
                "a form sent again after a redirect",
                None,
            ),
            Kind::Form => (&shapes.form, "a form submission", None),
            Kind::Fetch if outgoing.body.is_none() && shapes.fetch_without_body.is_some() => {
                (&shapes.fetch_without_body, "a script's request", None)
            }
            Kind::Fetch => (&shapes.fetch, "a script's request", None),
            Kind::Image => (&shapes.image, "an image", None),
            Kind::Navigate if outgoing.after_form => (
                &shapes.after_form_redirect,
                "the redirect after a form submission",
                None,
            ),
            // Not captured: a link's redirect is taken to be the one after
            // a form, without the form's Cache-Control.
            Kind::Navigate if redirected => (
                &shapes.after_form_redirect,
                "the redirect after a form submission",
                Some("cache-control"),
            ),
            Kind::Navigate => (&shapes.link, "following a link", None),
        };
        let shape = shape.as_ref().ok_or_else(|| {
            FetchError::invalid(format!(
                "the {} profile has no capture of {what} yet",
                shapes.profile
            ))
        })?;
        let referer = outgoing.referer_url(target);
        let relation = referer
            .as_ref()
            .map(|r| outgoing.furthest.max(Relation::between(r, target)));
        let method = wreq::Method::from_bytes(outgoing.method.as_bytes())
            .map_err(|_| FetchError::invalid(format!("bad method {:?}", outgoing.method)))?;
        let mut names: Vec<String> = Vec::new();
        let client = match (&self.script_client, &self.image_client, outgoing.kind) {
            (Some(script), _, Kind::Fetch) => script,
            (_, Some(image), Kind::Image) => image,
            _ => &self.client,
        };
        let mut request = client.request(method, uri.clone()).default_headers(false);
        if let Some(timeout) = outgoing.policy.timeout {
            request = request.timeout(timeout);
        }
        let overridden = |name: &str| caller.iter().any(|(_, n, _)| n.as_str() == name);
        for (raw, value) in &shape.headers {
            let name = raw.to_ascii_lowercase();
            if without == Some(name.as_str()) {
                continue;
            }
            names.push(raw.clone());
            let value = match name.as_str() {
                // Host comes from the URL, Content-Length from the body and
                // Cookie from the jar; here they only hold their places.
                "host" | "content-length" | "cookie" => None,
                "content-type" => outgoing.body.as_ref().and(outgoing.content_type.clone()),
                // Sent with a body, and by a script to another origin;
                // "null" once a redirect has repeated the body to another
                // origin, or from https to http.
                "origin" => referer
                    .as_ref()
                    .filter(|_| outgoing.body.is_some() || relation != Some(Relation::SameOrigin))
                    .map(|r| {
                        if outgoing.tainted || downgrade(r, target) {
                            "null".to_string()
                        } else {
                            r.origin().ascii_serialization()
                        }
                    }),
                // The whole URL within the origin, only the origin across
                // one, and nothing from https to http: browsers' default
                // referrer policy.
                "referer" => {
                    referer
                        .as_ref()
                        .filter(|r| !downgrade(r, target))
                        .map(|r| match relation {
                            Some(Relation::SameOrigin) => {
                                let mut r = r.clone();
                                r.set_fragment(None);
                                r.to_string()
                            }
                            _ => format!("{}/", r.origin().ascii_serialization()),
                        })
                }
                "sec-fetch-site" => Some(relation.map_or("none", Relation::header).to_string()),
                _ if value.is_empty() => None,
                _ => Some(value.clone()),
            };
            if let Some(value) = value
                && !overridden(&name)
            {
                let value = HeaderValue::from_str(&value)
                    .map_err(|_| FetchError::invalid(format!("bad value for header {raw}")))?;
                request = request.header(
                    HeaderName::from_bytes(name.as_bytes())
                        .map_err(|_| FetchError::invalid(format!("bad header name {raw}")))?,
                    value,
                );
            }
        }
        for (raw, name, _) in caller {
            if !shape
                .headers
                .iter()
                .any(|(k, _)| k.eq_ignore_ascii_case(name.as_str()))
            {
                names.push(raw.to_string());
            }
        }
        if self.expects_http2(uri) {
            for (raw, value) in &shape.http2_headers {
                names.push(raw.clone());
                let name = HeaderName::from_bytes(raw.to_ascii_lowercase().as_bytes())
                    .map_err(|_| FetchError::invalid(format!("bad header name {raw}")))?;
                if !overridden(name.as_str()) {
                    let value = HeaderValue::from_str(value)
                        .map_err(|_| FetchError::invalid(format!("bad value for header {raw}")))?;
                    request = request.header(name, value);
                }
            }
        }
        // A redirect keeps its own order, a login and all.
        let redirect =
            matches!(outgoing.kind, Kind::Navigate) && (outgoing.after_form || redirected);
        let order = if has_login(caller) && !shape.login_header_order.is_empty() {
            ordered(&names, &shape.login_header_order)
        } else if !redirect && has_login(caller) {
            ordered(&names, &self.login_order)
        } else {
            ordered(&names, &[])
        };
        if self.remembers_http1 && uri.scheme_str() == Some("https") && !self.expects_http2(uri) {
            request = request.version(Version::HTTP_11);
        }
        for (_, name, value) in caller {
            request = request.header(name.clone(), value.clone());
        }
        if let Some(body) = &outgoing.body {
            request = request.body(body.clone());
        }
        #[cfg(not(feature = "http3"))]
        let _ = route;
        #[cfg(feature = "http3")]
        if let Some(route) = route {
            let h3 = H3 {
                typed: false,
                body: outgoing.body.clone().map(Bytes::from),
                timeout: outgoing.policy.timeout,
                idempotent: outgoing.idempotent(),
            };
            return self.send_h3(route, request, order, sent, view, h3).await;
        }
        self.over_tcp(request, order, sent, view).await
    }

    /// A request's first connection over TCP, made again if its handshake
    /// breaks, as the profile's browser does (`dispatch_again`).
    async fn over_tcp(
        &self,
        request: wreq::RequestBuilder,
        order: OrigHeaderMap,
        sent: Option<&Sent>,
        view: Option<JarView>,
    ) -> Result<wreq::Response, FetchError> {
        dispatch_again(
            request,
            order,
            sent,
            view,
            &self.again,
            false,
            self.again.attempts,
        )
        .await
    }

    /// A request whose HTTPS record sends it to the origin as it was: a
    /// failed connection is made again once, as nsHttpTransaction::
    /// PrepareConnInfoForRetry goes back to the origin's connection info
    /// for a record without ECH (`origin_again`).
    #[cfg(feature = "http3")]
    async fn to_origin_from_records(
        &self,
        request: wreq::RequestBuilder,
        order: OrigHeaderMap,
        sent: Option<&Sent>,
        view: Option<JarView>,
    ) -> Result<wreq::Response, FetchError> {
        // With Happy Eyeballs, as if there were no record.
        if !self.again.records {
            let attempts = self.again.attempts;
            return dispatch_again(request, order, sent, view, &self.again, false, attempts).await;
        }
        let next = request.try_clone();
        let first = dispatch_again(
            request,
            order.clone(),
            sent,
            view.clone(),
            &self.again,
            false,
            1,
        );
        match (first.await, next) {
            (Err(e), Some(next)) => self.origin_again(e, next, order, sent, view).await,
            (done, _) => done,
        }
    }

    /// After a request from an HTTPS record that sends it to the origin
    /// failed its first connection with `error`: made again at the origin
    /// after any error AllowedErrorForTransactionRetry takes (a handshake
    /// error, a reset, a refusal, a timeout), and that connection only as
    /// `dispatch_again` says.
    #[cfg(feature = "http3")]
    async fn origin_again(
        &self,
        error: FetchError,
        request: wreq::RequestBuilder,
        order: OrigHeaderMap,
        sent: Option<&Sent>,
        view: Option<JarView>,
    ) -> Result<wreq::Response, FetchError> {
        let retried = matches!(
            error.kind,
            FetchErrorKind::Connect | FetchErrorKind::Tls | FetchErrorKind::Timeout
        );
        if !retried || self.again.attempts < 2 {
            return Err(error);
        }
        let left = self.again.attempts - 1;
        dispatch_again(request, order, sent, view, &self.again, true, left).await
    }

    /// After `request`'s own first connection, made ahead of it, failed
    /// with `error`: made again as `dispatch_again` says, or the error.
    #[cfg(feature = "http3")]
    async fn after_failed(
        &self,
        error: wreq::Error,
        request: wreq::RequestBuilder,
        order: OrigHeaderMap,
        sent: Option<&Sent>,
        view: Option<JarView>,
    ) -> Result<wreq::Response, FetchError> {
        let left = self.again.attempts.saturating_sub(1);
        if left == 0 || !handshake_broke(&error) {
            return Err(error.into());
        }
        dispatch_again(request, order, sent, view, &self.again, true, left).await
    }

    /// Sends a request built for wreq over HTTP/3 instead, its headers
    /// handed over as Firefox hands its own to neqo: the HTTP/1.1 lines in
    /// order, lowercase, without the ones HTTP/3 forbids (Firefox's
    /// `is_excluded_header`), and with `Alt-Used` where Connection was.
    /// Cookies go in one field, as Firefox's do; the jar keeps what the
    /// response sets, and the body is decompressed as wreq would. A request
    /// HTTP/3 can't carry goes over TCP as it was built, without Alt-Used.
    #[cfg(feature = "http3")]
    async fn send_h3(
        &self,
        (routes, way): Route,
        request: wreq::RequestBuilder,
        order: OrigHeaderMap,
        sent: Option<&Sent>,
        view: Option<JarView>,
        h3: H3,
    ) -> Result<wreq::Response, FetchError> {
        use wreq::cookie::CookieStore;
        use wreq_proto::ext::OnPreserveHeaderCallback;
        let route = match way {
            Way::Go(route) => route,
            // Safari asks for the records alongside the addresses and
            // connects once both are in, over QUIC first if the records
            // offer h3 (Apple's Tommy Pauly on DNSOP, 2020-09-25).
            // Chrome's connections all wait for the host resolution, which
            // gives the HTTPS answer little time past the addresses
            // (HostResolverDnsTask), and QUIC goes first if it offers h3.
            Way::Lookup(lookup) if routes.alt_svc_first() => {
                match routes.adopt_when_found(lookup).await {
                    Some(route) => route,
                    None => return self.over_tcp(request, order, sent, view).await,
                }
            }
            Way::Lookup(lookup) if routes.waits_for_records() => {
                match tokio::time::timeout(crate::h3::RECORD_WAIT, routes.adopt_when_found(lookup))
                    .await
                {
                    Ok(Some(route)) => route,
                    _ => return self.over_tcp(request, order, sent, view).await,
                }
            }
            Way::Lookup(lookup) => 'lookup: {
                let mut found = Box::pin(routes.adopt_when_found(lookup));
                // shortcut: the delay runs from here, not from the address
                // answer; time it from that if a test ever needs to.
                // Under Happy Eyeballs no connection starts until the HTTPS
                // record has answered, or the resolution delay has passed
                // since the addresses did (happy-eyeballs 2.0.0,
                // move_on_without_timeout and move_on_with_timeout).
                if routes.happy_eyeballs() {
                    let delay = crate::h3::HAPPY_EYEBALLS_RESOLUTION_DELAY;
                    match tokio::time::timeout(delay, &mut found).await {
                        Ok(Some(route)) => break 'lookup route,
                        Ok(None) => return self.over_tcp(request, order, sent, view).await,
                        Err(_) => {}
                    }
                }
                // The TCP connection starts now; records that come in while
                // it's being made, and send the request over HTTP/3, take it
                // (nsHttpTransaction::OnHTTPSRRAvailable). The connection
                // goes on to wait in the pool, as Firefox's half-open one
                // does once no transaction is left for it
                // (DnsAndConnectSocket::SetupConn).
                let Some(mut connecting) = preconnect(&request, None) else {
                    return self.over_tcp(request, order, sent, view).await;
                };
                let adopted = tokio::select! {
                    biased;
                    made = &mut connecting => match made {
                        // Under Happy Eyeballs a failed attempt fails the
                        // connection only once no DNS query is left
                        // (happy-eyeballs, HappyEyeballs::failed): the
                        // record may yet give a route.
                        Ok(Err(e)) if routes.happy_eyeballs() => match found.await {
                            Some(route) => break 'lookup route,
                            None => return self.after_failed(e, request, order, sent, view).await,
                        },
                        Ok(Err(e)) => return self.after_failed(e, request, order, sent, view).await,
                        _ => return self.over_tcp(request, order, sent, view).await,
                    },
                    route = &mut found => route,
                };
                match adopted {
                    // The connection being made is the record's own.
                    Some(route)
                        if !connecting.is_finished()
                            && !route.h3
                            && route.from.as_ref().is_some_and(|f| f.tcp.is_none()) =>
                    {
                        return match connecting.await {
                            Ok(Err(e)) if !self.again.records => {
                                self.after_failed(e, request, order, sent, view).await
                            }
                            Ok(Err(e)) => {
                                self.origin_again(e.into(), request, order, sent, view)
                                    .await
                            }
                            _ => self.over_tcp(request, order, sent, view).await,
                        };
                    }
                    Some(route) if !connecting.is_finished() => route,
                    _ => {
                        if let Ok(Err(e)) = connecting.await {
                            return self.after_failed(e, request, order, sent, view).await;
                        }
                        return self.over_tcp(request, order, sent, view).await;
                    }
                }
            }
        };
        if !route.h3 {
            if let Some(from) = route.from.clone()
                && let Some(tcp) = from.tcp.clone()
            {
                let going = Going {
                    fetcher: self,
                    routes: &routes,
                    partition: &route.partition,
                    no_h3: false,
                    h3,
                };
                return send_from_records(&from, Next::To(tcp), request, order, sent, view, going)
                    .await;
            }
            if route.from.is_some() {
                return self
                    .to_origin_from_records(request, order, sent, view)
                    .await;
            }
            let happy_eyeballs = routes.happy_eyeballs();
            return send_h2(
                route,
                request,
                order,
                sent,
                view,
                &self.again,
                happy_eyeballs,
            )
            .await;
        }
        let again = h3.clone();
        let tcp = request.try_clone();
        let (_, request) = request.build_split();
        let request = request?;
        let uri = request.uri().clone();
        let mut headers = if h3.typed {
            (*self.default_headers).clone()
        } else {
            HeaderMap::new()
        };
        for name in request.headers().keys() {
            headers.remove(name);
        }
        for (name, value) in request.headers() {
            headers.append(name, value.clone());
        }
        // wreq writes Content-Length from the body; Firefox's lines have it.
        if let Some(body) = &h3.body {
            headers.insert(wreq::header::CONTENT_LENGTH, HeaderValue::from(body.len()));
        }
        if let Some(view) = &view
            && let wreq::cookie::Cookies::Compressed(cookie) = view.cookies(&uri, Version::HTTP_11)
        {
            headers.insert(wreq::header::COOKIE, cookie);
        }
        order.call(&mut headers);
        let host = uri.host().unwrap_or_default().to_string();
        // Only for an Alt-Svc alternative (nsHttpChannel::BeginConnect), not
        // a route from an HTTPS record.
        let alt_used =
            route
                .record
                .is_none()
                .then(|| match route.alternative.strip_suffix(":443") {
                    Some(default_port) => default_port.to_string(),
                    None => route.alternative.clone(),
                });
        let mut lines: Vec<(String, Vec<u8>)> = Vec::with_capacity(headers.len() + 1);
        // Chrome sends no Alt-Used (it drops Connection as HTTP/3 forbids).
        let with_alt_used = routes.alt_used();
        for (name, value) in &headers {
            match name.as_str() {
                "connection" => {
                    if let Some(a) = alt_used.clone().filter(|_| with_alt_used) {
                        let line = ("alt-used".to_string(), a.into_bytes());
                        // An Authorization right before Connection goes
                        // after Alt-Used in Firefox's request head: its
                        // HTTP/1.1 lines are `Authorization, Connection`,
                        // its HTTP/3 ones `alt-used, authorization`
                        // (profiles/firefox-160-macos.auth.h3.capture.json).
                        match lines.last() {
                            Some((last, _)) if last == "authorization" => {
                                lines.insert(lines.len() - 1, line);
                            }
                            _ => lines.push(line),
                        }
                    }
                }
                "host" | "keep-alive" | "proxy-connection" | "te" | "transfer-encoding"
                | "upgrade" | "sec-websocket-key" => {}
                other => lines.push((other.to_string(), value.as_bytes().to_vec())),
            }
        }
        if with_alt_used
            && !headers.contains_key(wreq::header::CONNECTION)
            && let Some(alt_used) = alt_used
        {
            lines.push(("alt-used".into(), alt_used.into_bytes()));
        }
        if let Some(sent) = sent {
            *sent.lock().unwrap_or_else(|e| e.into_inner()) = lines.clone();
        }
        // Put back if a race's TCP request had begun recording its own.
        let recorded = sent.map(|_| lines.clone());
        let accept_encoding = headers.get(wreq::header::ACCEPT_ENCODING).cloned();
        let authority = match uri.port_u16() {
            Some(port) => format!("{host}:{port}"),
            None => host.clone(),
        };
        let deadline = tokio::time::Instant::now() + h3.timeout.unwrap_or(self.timeout);
        let request = crate::h3::Request {
            method: request.method().as_str().to_string(),
            authority,
            path: uri
                .path_and_query()
                .map_or("/".to_string(), |p| p.as_str().to_string()),
            headers: lines,
            body: h3.body,
        };
        // Kept for Happy Eyeballs' restarts, which send it again.
        let resend = (!self.again.records).then(|| request.clone());
        let answer = tokio::time::timeout_at(
            deadline,
            routes.send(&route, &host, request, deadline, h3.idempotent),
        )
        .await
        .map_err(|_| {
            FetchError::new(
                FetchErrorKind::Timeout,
                format!("{uri}: no answer over HTTP/3 in time"),
            )
        })??;
        let answer = match answer {
            crate::h3::Answer::Race(mut pending) if routes.is_chrome() => {
                // A TCP connection is opened now, and the request goes to
                // whichever is up first: over TCP once its connection is
                // made (or at once, on one already open), over HTTP/3 if
                // that came up while it was still being made.
                // Known limit: one that loses finishes its TLS handshake and
                // closes. Chrome's socket pool keeps it idle
                // (ClientSocketHandle::Reset leaves its connect job running),
                // with no HTTP/2 preface until a request uses it, which
                // wreq can't do.
                let state = Arc::new(std::sync::atomic::AtomicU8::new(0));
                let won = match tcp.as_ref().and_then(wreq::RequestBuilder::try_clone) {
                    Some(racing) => {
                        let over_tcp = RACE.scope(
                            state.clone(),
                            dispatch(racing, order.clone(), sent, view.clone()),
                        );
                        tokio::pin!(over_tcp);
                        tokio::select! {
                            biased;
                            done = &mut over_tcp => {
                                if done.is_ok() {
                                    routes.tcp_answered(&route, &host);
                                }
                                return done;
                            }
                            up = pending.up() => {
                                let racing = state.load(std::sync::atomic::Ordering::Relaxed);
                                if !up || racing != RACING {
                                    let done = over_tcp.await;
                                    if done.is_ok() {
                                        routes.tcp_answered(&route, &host);
                                    }
                                    return done;
                                }
                            }
                        }
                        true
                    }
                    None => pending.up().await,
                };
                if won && let (Some(sent), Some(lines)) = (sent, recorded) {
                    *sent.lock().unwrap_or_else(|e| e.into_inner()) = lines;
                }
                h3_answer(
                    routes.send_pending(&route, &host, pending, deadline, h3.idempotent),
                    deadline,
                    &uri,
                )
                .await
            }
            crate::h3::Answer::Race(mut pending) => {
                // A TCP connection is opened now, as Firefox's backup timer
                // opens one (nsHttpTransaction::OnHttp3BackupTimer, a
                // FallbackTransaction), and the request goes to whichever is
                // up first: over TCP once its connection is made (or at
                // once, on one already open), over HTTP/3 if that came up
                // while it was still being made. A TCP connection that
                // fails leaves the request to HTTP/3 (OnBackupConnectionReady
                // hears only of success). One that loses waits in the pool
                // for the next request, as Firefox's does.
                // From an HTTPS record, the backup goes where
                // PrepareFastFallbackConnInfo sends it, or nowhere.
                let ech_used = route.record.as_ref().is_some_and(Option::is_some);
                let fallback_to = route.from.as_ref().map(|f| f.fast_fallback(ech_used));
                let fallback = match fallback_to.clone() {
                    None | Some(Some(None)) => tcp
                        .as_ref()
                        .and_then(wreq::RequestBuilder::try_clone)
                        .map(|r| (r, None)),
                    Some(Some(Some(to))) => tcp
                        .as_ref()
                        .and_then(wreq::RequestBuilder::try_clone)
                        .and_then(|r| route.from.as_ref().and_then(|f| to_record(r, f, &to))),
                    Some(None) => None,
                };
                // Firefox's backup for an Alt-Svc alternative goes to an
                // entry of its own: the FallbackTransaction's connection info
                // has no partition key, the restarted request's has. So the
                // request never rides it, and makes a connection of its own
                // (recorded from Firefox 160.0.1 for #436, and from 161.0 and
                // 162.0.1 without Happy Eyeballs). With it, Firefox 161.0 and
                // 162.0.1 sent the request over the attempt's TCP connection,
                // which offered compress_certificate, with no restart.
                let apart = route.from.is_none() && self.again.records;
                let mut backup = fallback.as_ref().and_then(|(r, require)| match apart {
                    true => r
                        .try_clone()
                        .map(|r| r.group(wreq::Group::new("fallback")))
                        .and_then(|r| preconnect(&r, *require)),
                    false => preconnect(r, *require),
                });
                let mut restart = None;
                let won = loop {
                    let Some(connecting) = backup.as_mut() else {
                        break pending.up().await;
                    };
                    tokio::select! {
                        biased;
                        made = connecting => match made {
                            // Its handshake is over, done or failed, so the
                            // request moves to TCP (OnBackupConnectionReady):
                            // a restart, IS_RETRY, on a connection of its own.
                            Ok(made) if apart && made.as_ref().map_or_else(reached, |_| true) => {
                                let (tcp, _) = fallback.expect("a backup is made from it");
                                let left = self.again.attempts.saturating_sub(1);
                                let done = dispatch_again(tcp, order, sent, view, &self.again, true, left).await;
                                if done.is_ok() {
                                    routes.tcp_answered(&route, &host);
                                }
                                return done;
                            }
                            Ok(Ok(v)) if fallback.as_ref().and_then(|f| f.1).is_none_or(|r| r == v) => {
                                let (tcp, _) = fallback.expect("a backup is made from it");
                                // With Happy Eyeballs, the QUIC attempt TCP
                                // beat is given up, fresh or resumed: Firefox
                                // 161.0 sent nothing more on it, nor a
                                // CONNECTION_CLOSE.
                                // shortcut: a PTO probe Firefox had queued as
                                // TCP came up still went out; this drops it
                                // too. Follow it if a recording shows a peer
                                // that tells the two apart.
                                if !self.again.records {
                                    // First the request it holds (sent in
                                    // 0-RTT on a resumed one), so the attempt
                                    // has nothing left in flight when it hears
                                    // it's given up, not once TCP has answered.
                                    drop(pending);
                                    routes.abandon(&route, &host);
                                }
                                let done = dispatch(tcp, order, sent, view).await;
                                if done.is_ok() {
                                    routes.tcp_answered(&route, &host);
                                }
                                return done;
                            }
                            // Its handshake failed. Firefox moves the request
                            // to the backup's route once its handshake is
                            // over, failed or not (OnBackupConnectionReady,
                            // HandleFallback): a restart, so with IS_RETRY,
                            // and the request goes on from there.
                            Ok(Err(e)) if route.from.is_some() && reached(&e) => {
                                let from = route.from.as_ref().expect("checked");
                                let (tcp, _) = fallback.expect("a backup is made from it");
                                // With Happy Eyeballs the backup's failure is the
                                // request's: made again on its route if it was
                                // reset or closed, else the end.
                                if !self.again.records {
                                    if !handshake_broke(&e) {
                                        // The attempt is over, QUIC with it
                                        // (Firefox 161.0 sent nothing more).
                                        routes.abandon(&route, &host);
                                        return Err(e.into());
                                    }
                                    restart = Some(tcp);
                                    break false;
                                }
                                // The move to the backup's route takes HTTP/3's
                                // place in max-attempts, one restart, as
                                // HTTP/3 failing would (nsHttpTransaction::
                                // Restart): the backup isn't a restart.
                                let after = from.after(from.attempts + 1);
                                let going = Going {
                                    fetcher: self,
                                    routes: &routes,
                                    partition: &route.partition,
                                    no_h3: true,
                                    h3: again.clone(),
                                };
                                return match fallback_to.flatten().flatten() {
                                    Some(to) => {
                                        send_from_records(&after, Next::To(to), tcp, order, sent, view, going)
                                            .await
                                    }
                                    None => {
                                        let left = self.again.attempts.saturating_sub(from.attempts + 1);
                                        dispatch_again(tcp, order, sent, view, &self.again, true, left)
                                            .await
                                    }
                                };
                            }
                            _ => backup = None,
                        },
                        up = pending.up() => break up,
                    }
                };
                if !won
                    && route.from.is_none()
                    && let Some(tcp) = tcp
                {
                    // HTTP/3 failed: Firefox makes the request again over
                    // TCP (IS_RETRY), on a connection of its own, the
                    // backup's being in another entry.
                    drop(backup);
                    let left = self.again.attempts.saturating_sub(1);
                    let done =
                        dispatch_again(tcp, order, sent, view, &self.again, true, left).await;
                    if done.is_ok() {
                        routes.tcp_answered(&route, &host);
                    }
                    return done;
                }
                if won && let (Some(sent), Some(lines)) = (sent, recorded) {
                    *sent.lock().unwrap_or_else(|e| e.into_inner()) = lines;
                }
                if let (Some(tcp), Some(request)) = (restart, resend) {
                    drop((backup, pending));
                    let restarted = self.restarts(
                        &routes,
                        &route,
                        &host,
                        request,
                        (deadline, &uri, h3.idempotent),
                        tcp,
                        (order.clone(), sent, view.clone()),
                    );
                    match restarted.await {
                        ControlFlow::Break(done) => return done,
                        ControlFlow::Continue(answer) => answer,
                    }
                } else {
                    h3_answer(
                        routes.send_pending(&route, &host, pending, deadline, h3.idempotent),
                        deadline,
                        &uri,
                    )
                    .await
                }
            }
            crate::h3::Answer::Response(answer) => Ok(answer),
            crate::h3::Answer::Tcp => Err(None),
        };
        let answer = match (answer, tcp) {
            (Ok(answer), _) => answer,
            (Err(Some(e)), _) => return Err(e),
            (Err(None), Some(tcp)) if let Some(from) = route.from.as_ref() => {
                // An HTTP/3 connection from a record failed: on as
                // PrepareConnInfoForRetry goes.
                let no_h3 = routes.ruled_out_h3(&route, &host);
                // A server that rejected ECH and sent configurations to
                // retry with: the same record again with them
                // (SSL_ERROR_ECH_RETRY_WITH_ECH).
                let rejected = routes.ech_retry(&route, &host).map(Some);
                let (host, port) = route
                    .alternative
                    .rsplit_once(':')
                    .map_or((route.alternative.as_str(), ""), |(h, p)| (h, p));
                let failed = crate::https_rr::Route {
                    host: host.to_string(),
                    port: port.parse().unwrap_or(0),
                    alpn: "h3".into(),
                    ech: route.record.clone().flatten(),
                    no_alpn: false,
                };
                let next = Next::After(
                    failed,
                    rejected,
                    FetchError::new(
                        FetchErrorKind::Connect,
                        format!("{uri}: HTTP/3 failed, and no other record is left"),
                    ),
                );
                let going = Going {
                    fetcher: self,
                    routes: &routes,
                    partition: &route.partition,
                    no_h3,
                    h3: again,
                };
                return send_from_records(from, next, tcp, order, sent, view, going).await;
            }
            (Err(None), Some(tcp)) => {
                // HTTP/3 failed for the request, which Firefox then makes
                // again over TCP (nsHttpTransaction::Restart: IS_RETRY).
                let left = self.again.attempts.saturating_sub(1);
                let done = dispatch_again(tcp, order, sent, view, &self.again, true, left).await;
                if done.is_ok() {
                    routes.tcp_answered(&route, &host);
                }
                return done;
            }
            (Err(None), None) => {
                return Err(FetchError::new(
                    FetchErrorKind::Connect,
                    format!("{uri}: HTTP/3 failed, and the request can't be sent again"),
                ));
            }
        };
        if let Some(view) = &view {
            view.set_cookies(&mut answer.headers().get_all(SET_COOKIE).iter(), &uri);
        }
        Ok(crate::h3::decompressed(answer, accept_encoding).await)
    }

    /// What Firefox does under Happy Eyeballs once a reset failed the TCP
    /// connection a request raced against a QUIC one still being made:
    /// the transaction restarts with IS_RETRY (nsHttpTransaction::Restart)
    /// and makes an attempt of its own, which gives the last one up without
    /// a word to the server (HappyEyeballsConnectionAttempt::Abandon) and
    /// races QUIC on a new connection against TCP, made once the
    /// connection attempt delay is up
    /// (network.http.happy_eyeballs_connection_attempt_delay, 50 ms, as the
    /// record's fast fallback). Each reset does it again, up to the
    /// connections Firefox makes for a request (recorded from Firefox 161.0
    /// and 162.0.1: ten QUIC first flights, each with a TCP connection
    /// 50 ms after it). Break is the request's end over TCP; Continue, its
    /// answer over HTTP/3.
    #[cfg(feature = "http3")]
    #[allow(clippy::too_many_arguments, reason = "send_h3's own, handed on")]
    async fn restarts(
        &self,
        routes: &Arc<crate::h3::Routes>,
        route: &crate::h3::Route,
        host: &str,
        request: crate::h3::Request,
        (deadline, uri, idempotent): (tokio::time::Instant, &Uri, bool),
        mut tcp: wreq::RequestBuilder,
        (order, sent, view): (OrigHeaderMap, Option<&Sent>, Option<JarView>),
    ) -> ControlFlow<
        Result<wreq::Response, FetchError>,
        Result<http::Response<crate::h3::Body>, Option<FetchError>>,
    > {
        // The connection the backup was reset beside was the first.
        let mut left = self.again.attempts.saturating_sub(1);
        loop {
            routes.abandon(route, host);
            let sending = routes.send(route, host, request.clone(), deadline, idempotent);
            let mut pending = match tokio::time::timeout_at(deadline, sending).await {
                Ok(Ok(crate::h3::Answer::Race(pending))) => pending,
                Ok(Ok(crate::h3::Answer::Response(answer))) => {
                    return ControlFlow::Continue(Ok(answer));
                }
                Ok(Ok(crate::h3::Answer::Tcp)) => {
                    let done =
                        dispatch_again(tcp, order, sent, view, &self.again, true, left).await;
                    return ControlFlow::Break(done);
                }
                Ok(Err(e)) => return ControlFlow::Continue(Err(Some(e))),
                Err(_) => {
                    return ControlFlow::Continue(Err(Some(FetchError::new(
                        FetchErrorKind::Timeout,
                        format!("{uri}: no answer over HTTP/3 in time"),
                    ))));
                }
            };
            let next = (left > 1).then(|| tcp.try_clone()).flatten();
            let made = tokio::select! {
                biased;
                made = send_once(tcp, &order, sent, &view, &self.again, true) => Some(made),
                true = pending.up() => None,
            };
            match (made, next) {
                (None, _) => {
                    let sending = routes.send_pending(route, host, pending, deadline, idempotent);
                    return ControlFlow::Continue(h3_answer(sending, deadline, uri).await);
                }
                (Some(Err(e)), Some(next)) if handshake_broke(&e) => {
                    left -= 1;
                    tcp = next;
                }
                (Some(done), _) => {
                    match &done {
                        Ok(_) => routes.tcp_answered(route, host),
                        // The attempt is over, QUIC with it.
                        Err(_) => routes.abandon(route, host),
                    }
                    return ControlFlow::Break(done.map_err(Into::into));
                }
            }
        }
    }
}

/// A raced request's answer over HTTP/3, sent once its connection is up:
/// None if it goes over TCP after all.
#[cfg(feature = "http3")]
async fn h3_answer(
    sending: impl std::future::Future<Output = Result<crate::h3::Answer, FetchError>>,
    deadline: tokio::time::Instant,
    uri: &Uri,
) -> Result<http::Response<crate::h3::Body>, Option<FetchError>> {
    match tokio::time::timeout_at(deadline, sending).await {
        Ok(Ok(crate::h3::Answer::Response(answer))) => Ok(answer),
        Ok(Ok(_)) => Err(None),
        Ok(Err(e)) => Err(Some(e)),
        Err(_) => Err(Some(FetchError::new(
            FetchErrorKind::Timeout,
            format!("{uri}: no answer over HTTP/3 in time"),
        ))),
    }
}

/// `request` over a TCP connection to `to` (`host:port`) in place of its
/// URL's host and port, for the URL's origin all the same (its server
/// name, certificate and `:authority`). Such connections are pooled apart
/// from the origin's, as Firefox's routed connection info hashes apart.
#[cfg(feature = "http3")]
fn routed(request: wreq::RequestBuilder, to: &str) -> Option<wreq::RequestBuilder> {
    Some(request.connect_to(to.parse().ok()?))
}

/// Makes the TCP connection `request` would go over, in the background,
/// and leaves it idle in the pool, without sending `request`: Firefox's
/// backup and fallback connections (CreateBackupConnection, a speculative
/// transaction), which once made wait for the next request even if HTTP/3
/// carried this one. For HTTP/2 that's after its preface and SETTINGS.
/// Done once the connection is up, with the version it agreed on, or has
/// failed. With `require`, one that agreed on another is closed.
#[cfg(feature = "http3")]
fn preconnect(
    request: &wreq::RequestBuilder,
    require: Option<Version>,
) -> Option<tokio::task::JoinHandle<Result<Version, wreq::Error>>> {
    let request = request.try_clone()?.connect_only(require);
    let connecting = async move { request.send().await.map(|made| made.version()) };
    // A crawl hears of it as of its request's own connection.
    Some(match TOLD.try_with(Arc::clone) {
        Ok(tell) => tokio::spawn(TOLD.scope(tell, connecting)),
        Err(_) => tokio::spawn(connecting),
    })
}

/// `request` over TCP to an HTTPS record's route `to`, from records
/// `from`: its target and port, with its ECH configuration, and the
/// version its ALPN names, if it names one, which the connection has to
/// agree on (nsHttpConnection closes one whose ALPN isn't the record's NPN
/// token). A route that keeps the origin's host and port has no routed
/// host, and goes as the origin's connections do.
#[cfg(feature = "http3")]
fn to_record(
    request: wreq::RequestBuilder,
    from: &crate::h3::FromRecords,
    to: &crate::https_rr::Route,
) -> Option<(wreq::RequestBuilder, Option<Version>)> {
    let mut request = if from.keeps_origin(to) {
        request
    } else {
        routed(request, &format!("{}:{}", to.host, to.port))?
    };
    if let Some(ech) = &to.ech {
        request = request.ech_config_list(ech.clone());
    }
    let require = match to.alpn.as_str() {
        "h2" => Some(Version::HTTP_2),
        "http/1.1" => Some(Version::HTTP_11),
        _ => None,
    };
    Some((request, require))
}

/// Where a request from HTTPS records goes next over TCP.
#[cfg(feature = "http3")]
enum Next {
    /// To this record's route.
    To(crate::https_rr::Route),
    /// On from this route's failed connection, which the server rejected
    /// ECH on (with configurations to retry with, if any) or not, and the
    /// error to give if nowhere is left.
    After(crate::https_rr::Route, Option<Option<Vec<u8>>>, FetchError),
}

/// Sends `request`, whose route came from HTTPS records `from`, over TCP
/// as `next` says, and when a connection fails goes on as Firefox's
/// nsHttpTransaction::PrepareConnInfoForRetry does: without ECH, to the
/// origin; with it, again with the configurations a server that rejected
/// it sent, or without them if it sent none, else to the next record with
/// ECH, and to the origin only if some record has none
/// (network.dns.echconfig.fallback_to_origin_when_all_failed is false).
/// An h3 record next goes over HTTP/3, with its own fast fallback, unless
/// HTTP/3 has failed for the request.
/// At most network.http.request.max-attempts (10) connections for the
/// whole request, its HTTP/3 ones to records included.
#[cfg(feature = "http3")]
async fn send_from_records(
    from: &crate::h3::FromRecords,
    mut next: Next,
    request: wreq::RequestBuilder,
    order: OrigHeaderMap,
    sent: Option<&Sent>,
    view: Option<JarView>,
    going: Going<'_>,
) -> Result<wreq::Response, FetchError> {
    let h3_excluded = |target: &str| going.routes.excluded(target);
    let mut retries: Option<Vec<crate::https_rr::Route>> = None;
    // The connection that failed, if one did, was one of them.
    let mut attempts = from.attempts + usize::from(matches!(next, Next::After(..)));
    // Every connection after a failed one is made again (IS_RETRY).
    let mut retry = attempts > 0;
    let again = &going.fetcher.again;
    let left = |attempts: usize| again.attempts.saturating_sub(attempts);
    while attempts < 10 {
        let to = match next {
            Next::To(to) => to,
            Next::After(failed, rejected, error) => {
                if failed.ech.is_none() {
                    return dispatch_again(request, order, sent, view, again, true, left(attempts))
                        .await;
                }
                match rejected {
                    Some(Some(configs)) => crate::https_rr::Route {
                        ech: Some(configs),
                        ..failed
                    },
                    Some(None) => crate::https_rr::Route {
                        ech: None,
                        ..failed
                    },
                    None => {
                        let list = match &mut retries {
                            Some(list) => list,
                            None => {
                                let (all, list) = from.retries(&failed, going.no_h3, &h3_excluded);
                                if !all {
                                    let n = left(attempts);
                                    return dispatch_again(
                                        request, order, sent, view, again, true, n,
                                    )
                                    .await;
                                }
                                retries.insert(list)
                            }
                        };
                        // An h3 record put on the list before HTTP/3 failed
                        // for the request is passed over: Firefox never runs
                        // an HTTP/3 connection info with NS_HTTP_DISALLOW_HTTP3
                        // (nsHttpConnectionMgr::ProcessNewTransaction asserts
                        // it).
                        if going.no_h3 {
                            list.retain(|r| r.alpn != "h3");
                        }
                        if list.is_empty() {
                            return Err(error);
                        }
                        list.remove(0)
                    }
                }
            }
        };
        if to.alpn == "h3" {
            let left = retries.take();
            let route = from.h3_retry(going.partition, to, left, attempts);
            let way = (going.routes.clone(), Way::Go(route));
            let fetcher = going.fetcher;
            return Box::pin(fetcher.send_h3(way, request, order, sent, view, going.h3)).await;
        }
        let Some((mut routed, require)) = request.try_clone().and_then(|r| to_record(r, from, &to))
        else {
            return dispatch(request, order, sent, view).await;
        };
        if retry && let Some(tls) = &again.tls {
            routed = routed.tls_options(tls.clone());
        }
        attempts += 1;
        // The connection first, so a failed one can go on elsewhere.
        let connecting = routed.try_clone().map(|r| r.connect_only(require).send());
        let made = match connecting {
            Some(connecting) => connecting.await,
            None => return dispatch(routed, order, sent, view).await,
        };
        next = match made {
            Ok(made) if require.is_none_or(|v| v == made.version()) => {
                return dispatch(routed, order, sent, view).await;
            }
            Ok(_) => Next::After(
                to,
                None,
                FetchError::new(
                    FetchErrorKind::Connect,
                    "the connection agreed on another protocol than its HTTPS record's",
                ),
            ),
            Err(e) => {
                let rejected = ech_rejected(&e);
                // Happy Eyeballs: no other record after a failed one, but a
                // reset or closed one is made again where it went.
                if !again.records && rejected.is_none() {
                    if handshake_broke(&e) && attempts < again.attempts {
                        next = Next::To(to);
                        retry = true;
                        continue;
                    }
                    return Err(e.into());
                }
                Next::After(to, rejected, e.into())
            }
        };
        retry = true;
    }
    match next {
        Next::After(_, _, error) => Err(error),
        Next::To(_) => Err(FetchError::new(
            FetchErrorKind::Connect,
            "too many attempts",
        )),
    }
}

/// Whether a connection failed because the server rejected ECH, and the
/// configurations it sent to retry with, if any.
#[cfg(feature = "http3")]
fn ech_rejected(error: &wreq::Error) -> Option<Option<Vec<u8>>> {
    let mut source: Option<&(dyn std::error::Error + 'static)> = Some(error);
    while let Some(e) = source {
        if let Some(rejected) = e.downcast_ref::<wreq::tls::EchRejected>() {
            return Some(rejected.retry_configs().map(<[u8]>::to_vec));
        }
        source = e.source();
    }
    None
}

/// Sends a request to an `h2` alternative: over TCP to its host and port
/// (see [`routed`]), with `Alt-Used` (nsHttpChannel::BeginConnect) where
/// Connection would be, as over HTTP/3.
#[cfg(feature = "http3")]
async fn send_h2(
    route: crate::h3::Route,
    request: wreq::RequestBuilder,
    order: OrigHeaderMap,
    sent: Option<&Sent>,
    view: Option<JarView>,
    again: &Again,
    happy_eyeballs: bool,
) -> Result<wreq::Response, FetchError> {
    // Under Happy Eyeballs the alternative shares the origin's connection
    // entry, so Firefox 161.0 sent the origin's requests to the origin,
    // only with Alt-Used, and never connected to the alternative.
    let to = match happy_eyeballs {
        true => request.try_clone(),
        false => request
            .try_clone()
            .and_then(|r| routed(r, &route.alternative)),
    };
    let Some(routed) = to else {
        return dispatch(request, order, sent, view).await;
    };
    let alt_used = match route.alternative.strip_suffix(":443") {
        Some(host) => host.to_string(),
        None => route.alternative.clone(),
    };
    let mut placed = OrigHeaderMap::new();
    let mut put = false;
    for (name, _) in order.iter() {
        if name == wreq::header::CONNECTION {
            placed.insert("alt-used");
            put = true;
        }
        placed.insert(name.clone());
    }
    if !put {
        placed.insert("alt-used");
    }
    let routed = match &view {
        Some(view) => routed.cookie_provider(Arc::new(view.clone())),
        None => routed,
    };
    let first = send_raw(routed.header("alt-used", alt_used), placed, sent).await;
    // A connection to the alternative that broke during its handshake
    // (NS_ERROR_NET_RESET): Firefox makes the request again on the direct
    // route, the origin's, without Alt-Used and with IS_RETRY
    // (nsHttpTransaction::Restart, CloneAsDirectRoute,
    // RemoveAlternateServiceUsedHeader). Recorded from Firefox 160.0.1
    // for #436: one connection to the alternative, then nine to the origin.
    match first {
        Err(e) if again.attempts > 1 && handshake_broke(&e) => {
            let left = again.attempts - 1;
            dispatch_again(request, order, sent, view, again, true, left).await
        }
        done => Ok(done?),
    }
}

/// Proves an `h2` alternative `to` for `origin` with `client`'s TCP
/// connections, as Firefox's AltSvcTransaction does: a connection to it
/// with no request, which has to agree on HTTP/2 with a certificate for
/// the origin (MaybeValidate). It then waits in the pool for the origin's
/// requests; one that agreed on anything else is closed (DontReuse).
#[cfg(feature = "http3")]
async fn prove_h2(client: wreq::Client, origin: Url, to: String) -> bool {
    let Some(request) = routed(client.get(origin.as_str()), &to) else {
        return false;
    };
    let proof = request.connect_only(Some(Version::HTTP_2)).send().await;
    proof.is_ok_and(|r| r.version() == Version::HTTP_2)
}

/// What a request from HTTPS records needs to go on to an h3 record:
/// the fetcher and routes to send it with, its partition, whether HTTP/3
/// has failed for it, and what it needs over HTTP/3.
#[cfg(feature = "http3")]
struct Going<'a> {
    fetcher: &'a Fetcher,
    routes: &'a Arc<crate::h3::Routes>,
    partition: &'a str,
    no_h3: bool,
    h3: H3,
}

/// What a request over HTTP/3 needs besides what wreq's request holds.
#[cfg(feature = "http3")]
#[derive(Clone)]
struct H3 {
    /// A typed address, which gets the profile's headers by default.
    typed: bool,
    body: Option<Bytes>,
    timeout: Option<Duration>,
    /// Safe to send again over TCP after HTTP/3 failed under it.
    idempotent: bool,
}

/// A request's network partition: its top-level site, which Firefox keys
/// Alt-Svc alternatives and connections by.
#[cfg(feature = "http3")]
fn partition(outgoing: &Outgoing, url: &Url) -> String {
    outgoing
        .cookie_context(url)
        .top_level_site
        .unwrap_or_default()
}

/// The redirect Chrome makes up for an http URL whose host is HTTPS-only
/// (URLRequestHttpJob::OnStartCompleted on ERR_DNS_NAME_HTTPS_ONLY,
/// RedirectUtil::SynthesizeRedirectHeaders): a 307 to `to`, so the method
/// and body go on, that no server sent.
// shortcut: Chrome adds Access-Control-Allow-Origin and -Credentials when
// the request carries Origin. Netweir does no CORS, so they would only
// show on a 307 the caller asks to see; add them if one needs them.
#[cfg(feature = "http3")]
fn internal_redirect(to: &Url) -> wreq::Response {
    let response = http::Response::builder()
        .status(307)
        .header(LOCATION, to.as_str())
        .header("cross-origin-resource-policy", "Cross-Origin")
        .header("non-authoritative-reason", "DNS")
        .body(Bytes::new())
        .expect("a URL is a header value");
    wreq::Response::from(response)
}

/// The system proxy https requests (or, if not `https`, http ones) go
/// through, as wreq reads it (its `proxy::matcher::Builder::from_env`,
/// the only source without wreq's `system-proxy` feature): the first of
/// HTTPS_PROXY and https_proxy (HTTP_PROXY and http_proxy) that is set,
/// else of ALL_PROXY and all_proxy, if it's a proxy URL wreq can use, and
/// none at all under CGI (REQUEST_METHOD set). Given as the hosts
/// NO_PROXY (or no_proxy) leaves direct, which Firefox's
/// AltSvcMapping::AcceptableProxy lets move to HTTP/3.
#[cfg(feature = "http3")]
fn system_proxy(https: bool) -> Option<NoProxy> {
    let first = |names: [&str; 2]| names.iter().find_map(|n| std::env::var(n).ok());
    let usable = |value: Option<String>| {
        let uri = value?.parse::<Uri>().ok()?;
        let scheme = uri.scheme_str().unwrap_or("http");
        let known = ["http", "https", "socks4", "socks4a", "socks5", "socks5h"];
        (known.contains(&scheme) && uri.authority().is_some()).then_some(())
    };
    if std::env::var_os("REQUEST_METHOD").is_some() {
        return None;
    }
    let own = if https {
        ["HTTPS_PROXY", "https_proxy"]
    } else {
        ["HTTP_PROXY", "http_proxy"]
    };
    usable(first(own)).or_else(|| usable(first(["ALL_PROXY", "all_proxy"])))?;
    Some(NoProxy::new(
        &first(["NO_PROXY", "no_proxy"]).unwrap_or_default(),
    ))
}

/// A NO_PROXY list, matched as wreq's `proxy::matcher::NoProxy` matches it
/// (curl's rules): comma-separated addresses and networks, and domains
/// that cover their subdomains, a leading dot or not; `*` covers all.
#[cfg(feature = "http3")]
#[derive(Debug, Default)]
struct NoProxy {
    networks: Vec<ipnet::IpNet>,
    domains: Vec<String>,
}

#[cfg(feature = "http3")]
impl NoProxy {
    fn new(list: &str) -> NoProxy {
        let mut no = NoProxy::default();
        for part in list.split(',').map(str::trim) {
            if let Ok(net) = part.parse::<ipnet::IpNet>() {
                no.networks.push(net);
            } else if let Ok(ip) = part.parse::<std::net::IpAddr>() {
                no.networks.push(ip.into());
            } else if !part.is_empty() {
                no.domains.push(part.to_string());
            }
        }
        no
    }

    fn contains(&self, host: &str) -> bool {
        let host = host
            .strip_prefix('[')
            .and_then(|h| h.strip_suffix(']'))
            .unwrap_or(host);
        if let Ok(ip) = host.parse::<std::net::IpAddr>() {
            return self.networks.iter().any(|net| net.contains(&ip));
        }
        let tail = |d: &str| {
            host.len() >= d.len()
                && host.as_bytes()[host.len() - d.len()..].eq_ignore_ascii_case(d.as_bytes())
        };
        self.domains.iter().any(|d| {
            d.eq_ignore_ascii_case(host)
                || d.strip_prefix('.')
                    .is_some_and(|s| s.eq_ignore_ascii_case(host))
                || (tail(d)
                    && (d.starts_with('.')
                        || host.as_bytes().get(host.len().wrapping_sub(d.len() + 1))
                            == Some(&b'.')))
                || d == "*"
        })
    }
}

fn parse_url(url: &str) -> Result<Url, FetchError> {
    let parsed = Url::parse(url).map_err(|_| FetchError::invalid(format!("bad URL {url:?}")))?;
    if !matches!(parsed.scheme(), "http" | "https") || parsed.host_str().is_none() {
        return Err(FetchError::invalid(format!(
            "only http and https URLs can be fetched, not {url:?}"
        )));
    }
    Ok(parsed)
}

/// `host:port` of an https URL, the unit HTTP/2 support is known by.
fn https_origin(url: &Uri) -> Option<String> {
    (url.scheme_str() == Some("https")).then(|| {
        format!(
            "{}:{}",
            url.host().unwrap_or(""),
            url.port_u16().unwrap_or(443)
        )
    })
}

/// The most of a redirect's body read, and how long reading it may take.
const REDIRECT_BODY: usize = 64 << 10;
const REDIRECT_WAIT: Duration = Duration::from_secs(2);

/// A redirect as a Response, with as much of its body as `REDIRECT_BODY`
/// and `REDIRECT_WAIT` allow; true if that wasn't all of it.
async fn drain(url: String, response: wreq::Response) -> (Response, bool) {
    use http_body_util::BodyExt;
    let status = response.status().as_u16();
    let version = version_name(response.version());
    let headers = response_headers(&response);
    let mut body = Vec::new();
    let mut stream = wreq::Body::from(response);
    let read = tokio::time::timeout(REDIRECT_WAIT, async {
        while let Some(frame) = stream.frame().await {
            let Ok(frame) = frame else {
                return false;
            };
            let Ok(chunk) = frame.into_data() else {
                continue; // trailers
            };
            let room = REDIRECT_BODY - body.len();
            if chunk.len() > room {
                body.extend_from_slice(&chunk[..room]);
                return false;
            }
            body.extend_from_slice(&chunk);
        }
        true
    })
    .await;
    let whole = matches!(read, Ok(true));
    (
        Response {
            url,
            status,
            version,
            headers,
            body: body.into(),
            steps: Default::default(),
        },
        !whole,
    )
}

fn version_name(version: Version) -> &'static str {
    match version {
        Version::HTTP_09 => "HTTP/0.9",
        Version::HTTP_10 => "HTTP/1.0",
        Version::HTTP_11 => "HTTP/1.1",
        Version::HTTP_2 => "HTTP/2",
        Version::HTTP_3 => "HTTP/3",
        _ => "unknown",
    }
}

fn response_headers(response: &wreq::Response) -> Vec<(String, String)> {
    response
        .headers()
        .iter()
        .map(|(k, v)| {
            (
                k.as_str().to_string(),
                String::from_utf8_lossy(v.as_bytes()).into_owned(),
            )
        })
        .collect()
}

async fn into_response(
    url: String,
    response: wreq::Response,
    max_body: Option<u64>,
) -> Result<Response, FetchError> {
    let status = response.status().as_u16();
    let version = version_name(response.version());
    let headers = response_headers(&response);
    let body = match max_body {
        None => response.bytes().await?,
        Some(max) => read_at_most(&url, response, max).await?,
    };
    Ok(Response {
        url,
        status,
        version,
        headers,
        body,
        steps: Default::default(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(feature = "http3")]
    #[test]
    fn no_proxy_is_read_as_wreq_reads_it() {
        let no = NoProxy::new(" .example.com, intranet,10.0.0.0/8, ::1 ,");
        for direct in [
            "example.com",
            "WWW.Example.com",
            "intranet",
            "a.intranet",
            "10.1.2.3",
            "[::1]",
        ] {
            assert!(no.contains(direct), "{direct}");
        }
        for proxied in ["notexample.com", "xintranet", "11.0.0.1", "::2", "com"] {
            assert!(!no.contains(proxied), "{proxied}");
        }
        assert!(NoProxy::new("*").contains("anywhere.test"));
        assert!(!NoProxy::new("").contains("anywhere.test"));
    }
    use wreq::cookie::CookieStore;

    #[test]
    fn after_redirects_is_what_following_them_one_by_one_gives() {
        // A form POSTed on one site: 303 to a page there, which 307s on,
        // which 308s to another site.
        let first = Outgoing::form(
            b"q=1".to_vec(),
            Some("application/x-www-form-urlencoded".into()),
            Some("https://a.test/search".into()),
        );
        let hops = [
            (303, "https://a.test/submit"),
            (307, "https://a.test/results"),
            (308, "https://a.test/moved"),
        ];
        let end = "https://b.test/final";
        let mut by_hand = first.clone();
        for (i, (status, from)) in hops.iter().enumerate() {
            let to = hops.get(i + 1).map_or(end, |(_, next)| next);
            by_hand = by_hand.redirected(
                *status,
                &Url::parse(from).unwrap(),
                &Url::parse(to).unwrap(),
            );
        }
        let chain: Vec<(u16, String)> = hops.iter().map(|(s, u)| (*s, u.to_string())).collect();
        assert_eq!(first.after_redirects(&chain, end).unwrap(), by_hand);
        // The 303 made it a GET without a body, and the last hop left the
        // site it started on.
        assert_eq!(by_hand.method, "GET");
        assert!(by_hand.body.is_none());
        assert!(
            first
                .after_redirects(&[(302, "not a url".into())], end)
                .is_err()
        );
    }

    fn fetcher() -> Fetcher {
        Fetcher::new(FetchOptions::new(Profile::named("chrome").unwrap())).unwrap()
    }

    #[cfg(feature = "http3")]
    #[tokio::test]
    async fn the_record_check_and_the_connection_look_a_name_up_once() {
        // Firefox's canonical-name check and its TCP connection share one
        // host cache entry (network.dns.always_ai_canonname), so one
        // getaddrinfo serves both, and the next request's too.
        let server = netweir_fingerprint::Server::start().await.unwrap();
        let mut options = FetchOptions::new(Profile::named("firefox-160-macos").unwrap());
        options.verify_certificates = false;
        let fetcher = Fetcher::new(options).unwrap();
        let url = format!("https://localhost:{}/", server.port);
        fetcher.get(&url, &[]).await.unwrap();
        fetcher.get(&url, &[]).await.unwrap();
        let routes = fetcher.h3.as_ref().unwrap();
        // The record lookup's task may still be on its way.
        tokio::time::sleep(Duration::from_millis(200)).await;
        assert_eq!(routes.address_lookups(), 1);
    }

    #[test]
    fn plain_http_answers_say_nothing_about_https() {
        let f = fetcher();
        let https: Uri = "https://example.com/".parse().unwrap();
        f.note_version(&"http://example.com/".parse().unwrap(), Version::HTTP_11);
        assert!(f.expects_http2(&https));
        f.note_version(&https, Version::HTTP_11);
        assert!(!f.expects_http2(&https));
        // Another port on the same host is another server.
        assert!(f.expects_http2(&"https://example.com:8443/".parse().unwrap()));
        assert!(!f.expects_http2(&"http://example.com/".parse().unwrap()));
    }

    #[test]
    fn sites_are_told_apart_by_registrable_domain_and_scheme() {
        let rel = |a: &str, b: &str| Relation::between(&a.parse().unwrap(), &b.parse().unwrap());
        assert_eq!(
            rel("https://a.example.com/x", "https://a.example.com/y"),
            Relation::SameOrigin
        );
        assert_eq!(
            rel("https://a.example.com/", "https://b.example.com/"),
            Relation::SameSite
        );
        assert_eq!(
            rel("https://shop.example.co.uk/", "https://www.example.co.uk/"),
            Relation::SameSite
        );
        // co.uk is a public suffix: these are two different sites.
        assert_eq!(
            rel("https://example.co.uk/", "https://other.co.uk/"),
            Relation::CrossSite
        );
        assert_eq!(
            rel("http://example.com/", "https://example.com/"),
            Relation::CrossSite
        );
        assert_eq!(
            rel("https://127.0.0.1/", "https://localhost/"),
            Relation::CrossSite
        );
        assert_eq!(
            rel("https://example.com:8443/", "https://example.com/"),
            Relation::SameSite
        );
    }

    #[test]
    fn redirects_turn_posts_into_gets_as_browsers_do() {
        let (from, to): (Url, Url) = (
            "https://example.com/login".parse().unwrap(),
            "https://example.com/home".parse().unwrap(),
        );
        let form = Outgoing::form(b"a=1".to_vec(), None, Some("https://example.com/".into()));
        for status in [301, 302, 303] {
            let next = form.redirected(status, &from, &to);
            assert_eq!(next.method, "GET", "{status}");
            assert_eq!((next.body, next.content_type), (None, None), "{status}");
            assert!(next.after_form && next.kind == Kind::Navigate, "{status}");
            assert_eq!(
                next.referer, form.referer,
                "the form's page stays the referer"
            );
        }
        for status in [307, 308] {
            let next = form.redirected(status, &from, &to);
            assert_eq!(
                (next.method, next.kind, next.body, next.content_type),
                (
                    form.method.clone(),
                    form.kind,
                    form.body.clone(),
                    form.content_type.clone()
                ),
                "{status}"
            );
        }
        let script = Outgoing::fetch("POST", Some(b"{}".to_vec()), None, None);
        let next = script.redirected(303, &from, &to);
        assert_eq!((next.method.as_str(), next.kind), ("GET", Kind::Fetch));
        // A GET's redirect is a GET whatever the status.
        let link = Outgoing::link("https://example.com/".into());
        assert_eq!(link.redirected(302, &from, &to).method, "GET");
        // Sec-Fetch-Site after a redirect is the furthest the chain went.
        let away: Url = "https://other.org/".parse().unwrap();
        let next = link
            .redirected(302, &from, &away)
            .redirected(302, &away, &to);
        assert_eq!(next.furthest, Relation::CrossSite);
    }

    #[test]
    fn a_form_without_a_referer_keeps_its_origin_through_a_redirect() {
        let (from, to): (Url, Url) = (
            "https://example.com/login".parse().unwrap(),
            "https://example.com/home".parse().unwrap(),
        );
        let next = Outgoing::form(b"a=1".to_vec(), None, None).redirected(302, &from, &to);
        assert_eq!(next.referer.as_deref(), Some("https://example.com/"));
    }

    #[test]
    fn a_head_stays_a_head_after_a_303() {
        let (from, to): (Url, Url) = (
            "https://example.com/a".parse().unwrap(),
            "https://example.com/b".parse().unwrap(),
        );
        let head = Outgoing::fetch("HEAD", None, None, None);
        assert_eq!(head.redirected(303, &from, &to).method, "HEAD");
    }

    #[test]
    fn a_post_repeated_to_another_origin_is_tainted() {
        let (from, to): (Url, Url) = (
            "https://example.com/a".parse().unwrap(),
            "https://other.org/b".parse().unwrap(),
        );
        let form = Outgoing::form(b"a=1".to_vec(), None, Some("https://example.com/".into()));
        assert!(form.redirected(307, &from, &to).tainted);
        assert!(!form.redirected(307, &from, &from).tainted);
        // A 302 makes it a GET, which carries no Origin to taint.
        assert!(!form.redirected(302, &from, &to).tainted);
    }

    #[test]
    fn what_a_redirect_strips_from_the_callers_headers() {
        let start: Url = "https://example.com/a".parse().unwrap();
        let headers = vec![
            ("Content-Type".to_string(), "text/csv".to_string()),
            ("Authorization".to_string(), "Bearer x".to_string()),
            ("X-Keep".to_string(), "1".to_string()),
        ];
        let names = |o: &Outgoing| -> Vec<String> {
            o.callers_headers(&headers)
                .into_iter()
                .map(|(k, _)| k)
                .collect()
        };
        let post = Outgoing::fetch("POST", Some(b"a".to_vec()), None, None);
        assert_eq!(names(&post).len(), 3);
        let got = post.redirected(303, &start, &"https://example.com/b".parse().unwrap());
        assert_eq!(names(&got), ["Authorization", "X-Keep"]);
        let away = post.redirected(307, &start, &"https://other.org/".parse().unwrap());
        assert_eq!(names(&away), ["Content-Type", "X-Keep"]);
    }

    #[test]
    fn a_script_body_without_a_type_is_text() {
        let script = Outgoing::fetch("post", Some(b"hi".to_vec()), None, None);
        assert_eq!(script.method, "POST");
        assert_eq!(
            script.content_type.as_deref(),
            Some("text/plain;charset=UTF-8")
        );
        assert_eq!(Outgoing::fetch("GET", None, None, None).content_type, None);
    }

    #[test]
    fn only_http_and_https_urls_are_fetched() {
        assert!(parse_url("https://example.com/a?b").is_ok());
        for bad in [
            "ftp://example.com/",
            "file:///etc/passwd",
            "example.com",
            "",
            "https://",
        ] {
            assert_eq!(
                parse_url(bad).unwrap_err().kind,
                FetchErrorKind::Invalid,
                "{bad:?}"
            );
        }
    }

    #[test]
    fn a_proxy_login_is_hidden_from_logs() {
        assert_eq!(
            masked("http://ann:p%40ss@10.0.0.1:8080"),
            "http://***@10.0.0.1:8080"
        );
        assert_eq!(
            masked("socks5://ann@proxy:1080/"),
            "socks5://***@proxy:1080/"
        );
        assert_eq!(masked("http://proxy:8080"), "http://proxy:8080");
        assert_eq!(masked("ann:secret@proxy:8080"), "***@proxy:8080");
        let err = check_proxy("ftp://ann:secret@proxy:21").unwrap_err();
        assert!(!err.message.contains("secret"), "{}", err.message);
        // A password with an unencoded / ? # or @ is hidden whole.
        for raw in [
            "http://ann:se/cret@proxy:8080",
            "http://ann:se?cret@proxy:8080",
            "http://ann:se#cret@proxy:8080",
            "http://ann:se@cret@proxy:8080",
        ] {
            assert_eq!(masked(raw), "http://***@proxy:8080", "{raw}");
        }
    }

    #[test]
    fn a_proxy_login_that_isnt_percent_encoded_is_refused() {
        for raw in [
            "http://ann:se/cret@proxy:8080",
            "http://ann:se?cret@proxy:8080",
            "http://ann:se#cret@proxy:8080",
            "http://ann:se@cret@proxy:8080",
            "http://ann:se cret@proxy:8080",
        ] {
            let err = check_proxy(raw).unwrap_err();
            assert!(err.message.contains("percent-encode"), "{raw}: {err}");
            assert!(!err.message.contains("cret"), "{raw}: {err}");
        }
        for fine in [
            "http://ann:se%2Fcret@proxy:8080",
            "http://ann:se:cret@proxy:8080",
            "http://proxy:8080",
            "http://proxy:8080/",
            "socks5h://[::1]:1080",
        ] {
            assert!(check_proxy(fine).is_ok(), "{fine}");
        }
    }

    #[test]
    fn forgetting_a_host_drops_its_cookies_and_its_domains_and_no_others() {
        let a = fetcher();
        let b = Fetcher::sharing_cookies(FetchOptions::new(Profile::named("chrome").unwrap()), &a)
            .unwrap();
        let typed = Outgoing::navigate();
        a.add_set_cookies(
            "https://www.shop.example/",
            &typed,
            &["own=1; Path=/".into()],
        );
        a.add_set_cookies(
            "https://www.shop.example/cart/",
            &typed,
            &["deep=1; Path=/cart".into()],
        );
        a.add_set_cookies(
            "https://www.shop.example/",
            &typed,
            &["wide=1; Domain=shop.example".into()],
        );
        a.add_set_cookies("https://other.example/", &typed, &["own=2".into()]);
        a.add_set_cookies("https://api.shop.example/", &typed, &["api=1".into()]);
        let names = |f: &Fetcher| {
            let mut n: Vec<String> = f.jar().all().into_iter().map(|c| c.name).collect();
            n.sort();
            n
        };
        assert_eq!(names(&b), ["api", "deep", "own", "own", "wide"], "shared");
        b.forget("www.shop.example");
        assert_eq!(names(&a), ["api", "own"]);
        // Another jar on the same client is another visitor.
        let c = a.with_jar(Arc::new(Jar::new()));
        assert!(c.jar().is_empty());
        assert_eq!(names(&a), ["api", "own"]);
    }

    fn pairs(view: &JarView, url: &str, version: Version) -> Vec<String> {
        match view.cookies(&url.parse().unwrap(), version) {
            wreq::cookie::Cookies::Uncompressed(v) => {
                v.iter().map(|h| h.to_str().unwrap().to_owned()).collect()
            }
            wreq::cookie::Cookies::Compressed(h) => vec![h.to_str().unwrap().to_owned()],
            _ => Vec::new(),
        }
    }

    #[test]
    fn cookies_are_a_field_each_over_http2_and_one_field_over_http1() {
        let jar = Arc::new(Jar::new());
        let url = Url::parse("https://b.example/deep/x").unwrap();
        let view = JarView {
            jar: jar.clone(),
            newest_first: true,
            context: cookies::Context::typed(&url),
        };
        let set = |at: &str, cookie: &str| {
            let value = HeaderValue::from_str(cookie).unwrap();
            view.set_cookies(&mut std::iter::once(&value), &at.parse().unwrap());
        };
        set("https://a.example/", "sid=a; Path=/");
        set("https://b.example/", "t=x; Path=/");
        set("https://b.example/", "sid=b; Path=/");
        set("https://b.example/deep/", "p=1; Path=/deep");
        // Safari: newest first among equal paths.
        assert_eq!(
            pairs(&view, url.as_str(), Version::HTTP_2),
            ["p=1", "sid=b", "t=x"]
        );
        assert_eq!(
            pairs(&view, url.as_str(), Version::HTTP_11),
            ["p=1; sid=b; t=x"]
        );
        assert!(pairs(&view, "https://c.example/", Version::HTTP_2).is_empty());
    }

    #[test]
    fn a_requests_cookie_context_follows_where_it_comes_from() {
        let url = |s: &str| Url::parse(s).unwrap();
        let shop = url("https://shop.example/cart");
        let typed = Outgoing::navigate().cookie_context(&shop);
        assert!(!typed.cross_site && typed.navigation && typed.safe_method);
        let link = Outgoing {
            referer: Some("https://elsewhere.example/".into()),
            ..Outgoing::navigate()
        };
        let link = link.cookie_context(&shop);
        assert!(link.cross_site && link.navigation);
        assert_eq!(link.top_level_site.as_deref(), Some("https://shop.example"));
        let script = Outgoing::fetch(
            "POST",
            None,
            None,
            Some("https://www.elsewhere.example/page".into()),
        )
        .cookie_context(&shop);
        assert!(script.cross_site && !script.navigation && !script.safe_method);
        assert_eq!(
            script.top_level_site.as_deref(),
            Some("https://elsewhere.example")
        );
        let same = Outgoing::fetch("GET", None, None, Some("https://www.shop.example/".into()))
            .cookie_context(&shop);
        assert!(!same.cross_site);
    }
}
