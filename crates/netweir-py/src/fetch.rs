// SPDX-License-Identifier: AGPL-3.0-only
// Copyright 2026 James Conway and the Netweir contributors
//! Fetching from Python: `Fetcher.get` is awaitable, `Fetcher.get_blocking`
//! is for scripts. Both run on one shared tokio runtime with the GIL
//! released.

use std::sync::Arc;
use std::time::Duration;

use netweir_core::classify::{Outcome, classify};
use netweir_core::{
    Auth, FetchError as CoreError, FetchErrorKind, FetchOptions, Fetcher as CoreFetcher, Policy,
    Profile,
};
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::{PyBytes, PyList};

use crate::Node;

/// A `netweir.FetchError(message, kind)`, defined in Python so it can carry
/// a `kind` attribute.
pub(crate) fn fetch_error_value(py: Python<'_>, e: &CoreError) -> PyResult<Py<PyAny>> {
    let kind = match e.kind {
        FetchErrorKind::Invalid => "invalid",
        FetchErrorKind::Timeout => "timeout",
        FetchErrorKind::Connect => "connect",
        FetchErrorKind::Tls => "tls",
        FetchErrorKind::TooManyRedirects => "too_many_redirects",
        FetchErrorKind::Body => "body",
        FetchErrorKind::TooLarge => "too_large",
        FetchErrorKind::Step => "step",
        FetchErrorKind::Other => "other",
    };
    let class = py.import("netweir._errors")?.getattr("FetchError")?;
    let steps = crate::browser::outcomes_py(py, &e.steps)?;
    Ok(class.call1((e.message.clone(), kind, steps))?.unbind())
}

/// Raises `netweir.FetchError(message, kind)`.
fn fetch_error(e: CoreError) -> PyErr {
    // Called on Rust threads too, so counted for the atexit hook (aio.rs).
    crate::aio::attach(|py| match fetch_error_value(py, &e) {
        Ok(err) => PyErr::from_value(err.into_bound(py)),
        Err(err) => err,
    })
}

/// Fetch options from the arguments Fetcher and Crawler share.
/// `ca_certificates` is PEM, trusted in place of the bundled roots.
/// `http3` off keeps every request on TCP; a build without the http3
/// feature never leaves it.
#[allow(clippy::too_many_arguments)]
pub(crate) fn fetch_options(
    profile: &str,
    proxy: Option<String>,
    timeout: f64,
    verify: bool,
    ca_certificates: Option<Vec<u8>>,
    max_redirects: u32,
    http3: bool,
) -> PyResult<FetchOptions> {
    let profile = Profile::named(profile).map_err(|e| PyValueError::new_err(e.to_string()))?;
    let mut options = FetchOptions::new(profile);
    options.proxy = proxy;
    options.timeout = seconds(timeout)?;
    options.verify_certificates = verify;
    options.ca_certificates = ca_certificates;
    options.max_redirects = max_redirects;
    options.http3 = http3;
    Ok(options)
}

/// A timeout from Python's seconds.
fn seconds(timeout: f64) -> PyResult<Duration> {
    Duration::try_from_secs_f64(timeout)
        .ok()
        .filter(|t| !t.is_zero())
        .ok_or_else(|| PyValueError::new_err("timeout must be a positive number of seconds"))
}

/// A login from Python: (user, password), or (user, password, domain).
pub(crate) type AuthPy = (String, String, Option<String>);

/// A request's policy from the arguments `send` and the crawl's `submit`
/// share.
pub(crate) fn policy(
    timeout: Option<f64>,
    max_redirects: Option<u32>,
    dont_redirect: bool,
    auth: Option<AuthPy>,
) -> PyResult<Policy> {
    let auth = match auth {
        Some((user, password, domain)) => {
            let domain = domain.as_deref().map(_auth_domain).transpose()?;
            Some(Auth::new(user, password, domain))
        }
        None => None,
    };
    Ok(Policy {
        timeout: timeout.map(seconds).transpose()?,
        max_redirects,
        dont_redirect,
        auth,
    })
}

/// A login's domain as netweir_core's `auth_domain` checks it: the bare
/// host it goes to, or ValueError.
#[pyfunction]
pub(crate) fn _auth_domain(domain: &str) -> PyResult<String> {
    netweir_core::auth_domain(domain).map_err(PyValueError::new_err)
}

/// A policy as Python gets it back: (timeout, max_redirects,
/// dont_redirect, (user, password, domain) or None).
pub(crate) fn policy_py(p: Policy) -> (Option<f64>, Option<u32>, bool, Option<AuthPy>) {
    (
        p.timeout.map(|t| t.as_secs_f64()),
        p.max_redirects,
        p.dont_redirect,
        p.auth.map(|a| (a.user, a.password, a.domain)),
    )
}

/// A connection pool and cookie jar that sends every request as one
/// browser profile.
#[pyclass(frozen, module = "netweir")]
pub struct Fetcher {
    inner: CoreFetcher,
}

#[pymethods]
impl Fetcher {
    /// `ca_certificates` (PEM) are trusted in place of the bundled roots;
    /// `max_redirects` is how many redirects a request follows before it
    /// fails.
    #[new]
    #[pyo3(signature = (profile="chrome", proxy=None, timeout=30.0, verify=true, max_size=None, cookies=true, system_proxy=true, ca_certificates=None, max_redirects=netweir_core::MAX_REDIRECTS, http3=true))]
    #[allow(clippy::too_many_arguments)]
    fn new(
        profile: &str,
        proxy: Option<String>,
        timeout: f64,
        verify: bool,
        max_size: Option<u64>,
        cookies: bool,
        system_proxy: bool,
        ca_certificates: Option<Vec<u8>>,
        max_redirects: u32,
        http3: bool,
    ) -> PyResult<Fetcher> {
        let mut options = fetch_options(
            profile,
            proxy,
            timeout,
            verify,
            ca_certificates,
            max_redirects,
            http3,
        )?;
        options.max_body = max_size;
        options.cookies = cookies;
        options.system_proxy = system_proxy;
        // Everything that can fail here is a bad argument (profile, proxy).
        let inner = CoreFetcher::new(options).map_err(|e| PyValueError::new_err(e.message))?;
        Ok(Fetcher { inner })
    }

    /// Every cookie in the jar, oldest first, as dicts.
    fn cookies(&self, py: Python<'_>) -> PyResult<Py<PyAny>> {
        crate::cookies::cookie_list(py, &self.inner.jar().all())
    }

    /// The cookies named `name`, of `domain` (a host's own and the
    /// domain's; with a leading dot only the domain's) and `path` if given.
    #[pyo3(signature = (name, domain=None, path=None))]
    fn find_cookies(
        &self,
        py: Python<'_>,
        name: &str,
        domain: Option<&str>,
        path: Option<&str>,
    ) -> PyResult<Py<PyAny>> {
        crate::cookies::cookie_list(py, &self.inner.jar().find(name, domain, path))
    }

    /// Adds cookie dicts, as `cookies()` gives them, or a browser does:
    /// all of them, or, if one won't go in, none.
    fn add_cookies(&self, cookies: Vec<Bound<'_, PyAny>>) -> PyResult<()> {
        let cookies = cookies
            .iter()
            .map(|c| crate::cookies::cookie_from(c, false))
            .collect::<PyResult<Vec<_>>>()?;
        for c in &cookies {
            netweir_core::cookies::Jar::check(c, None).map_err(PyValueError::new_err)?;
        }
        for c in &cookies {
            self.inner
                .jar()
                .add(c, None)
                .map_err(PyValueError::new_err)?;
        }
        Ok(())
    }

    /// Removes the cookies `find_cookies` would find; how many.
    #[pyo3(signature = (name, domain=None, path=None))]
    fn remove_cookies(&self, name: &str, domain: Option<&str>, path: Option<&str>) -> usize {
        self.inner.jar().remove(name, domain, path)
    }

    /// Removes every cookie, or those of `domain` and its subdomains; how
    /// many.
    #[pyo3(signature = (domain=None))]
    fn clear_cookies(&self, domain: Option<&str>) -> usize {
        self.inner.jar().clear(domain)
    }

    /// The jar as a storage state dict (Playwright's form, no origins);
    /// with `path`, also written there, readable by its owner alone.
    #[pyo3(signature = (path=None))]
    fn storage_state(
        &self,
        py: Python<'_>,
        path: Option<std::path::PathBuf>,
    ) -> PyResult<Py<PyAny>> {
        let state = netweir_browser::StorageState {
            cookies: self.inner.jar().all(),
            origins: Vec::new(),
        };
        crate::cookies::storage_state_out(py, &state, path)
    }

    /// Adds a storage state's cookies: a path to its file, or its dict.
    /// One that won't go in is left out, and what's wrong with it given
    /// back, so the rest of a saved login still loads.
    fn load_storage_state(&self, source: Bound<'_, PyAny>) -> PyResult<Vec<String>> {
        let state = crate::cookies::storage_state_from(&source)?;
        Ok(state
            .cookies
            .iter()
            .filter_map(|c| self.inner.jar().add(c, None).err())
            .collect())
    }

    /// Awaitable GET. Resolves to a Response.
    #[pyo3(signature = (url, headers=None))]
    fn get<'py>(
        &self,
        py: Python<'py>,
        url: String,
        headers: Option<Vec<(String, String)>>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let fetcher = self.inner.clone();
        let headers = headers.unwrap_or_default();
        crate::aio::future_into_py(py, async move {
            let response = fetcher.get(&url, &headers).await.map_err(fetch_error)?;
            Ok(Response::from(response))
        })
    }

    /// Awaitable request of any kind. Resolves to a Response. With
    /// `follow=False` a redirect isn't followed: the 3xx is the response.
    /// `chain` is then the redirects that led here, each (status, the URL
    /// it came from), and the request is sent as the browser would send it
    /// at the end of them: the method, the page it comes from and the
    /// header order as the redirects left them. `timeout` (seconds) and
    /// `max_redirects` replace the fetcher's for this request; `auth` is
    /// (user, password) or (user, password, domain), sent as HTTP Basic
    /// (see netweir_core's `Auth`).
    #[pyo3(signature = (url, method="GET", kind="navigate", body=None, content_type=None, referer=None, headers=None, follow=true, chain=None, timeout=None, max_redirects=None, auth=None))]
    #[allow(clippy::too_many_arguments)]
    fn send<'py>(
        &self,
        py: Python<'py>,
        url: String,
        method: &str,
        kind: &str,
        body: Option<Vec<u8>>,
        content_type: Option<String>,
        referer: Option<String>,
        headers: Option<Vec<(String, String)>>,
        follow: bool,
        chain: Option<Vec<(u16, String)>>,
        timeout: Option<f64>,
        max_redirects: Option<u32>,
        auth: Option<AuthPy>,
    ) -> PyResult<Bound<'py, PyAny>> {
        let fetcher = self.inner.clone();
        let mut outgoing = outgoing(method, kind, body, content_type, referer)?;
        outgoing.policy = policy(timeout, max_redirects, false, auth)?;
        let headers = headers.unwrap_or_default();
        let chain = chain.unwrap_or_default();
        if !chain.is_empty() {
            outgoing = outgoing
                .after_redirects(&chain, &url)
                .map_err(fetch_error)?;
        }
        crate::aio::future_into_py(py, async move {
            let response = if follow {
                fetcher.send(&url, &outgoing, &headers).await
            } else {
                fetcher.once(&url, &outgoing, &headers, chain.len()).await
            };
            Ok(Response::from(response.map_err(fetch_error)?))
        })
    }

    /// `send` that blocks the calling thread (with the GIL released).
    /// With `follow=False` a redirect is the response.
    #[pyo3(signature = (url, method="GET", kind="navigate", body=None, content_type=None, referer=None, headers=None, follow=true, timeout=None, max_redirects=None, auth=None))]
    #[allow(clippy::too_many_arguments)]
    fn send_blocking(
        &self,
        py: Python<'_>,
        url: String,
        method: &str,
        kind: &str,
        body: Option<Vec<u8>>,
        content_type: Option<String>,
        referer: Option<String>,
        headers: Option<Vec<(String, String)>>,
        follow: bool,
        timeout: Option<f64>,
        max_redirects: Option<u32>,
        auth: Option<AuthPy>,
    ) -> PyResult<Response> {
        let mut outgoing = outgoing(method, kind, body, content_type, referer)?;
        outgoing.policy = policy(timeout, max_redirects, !follow, auth)?;
        let headers = headers.unwrap_or_default();
        let fetcher = self.inner.clone();
        wait(
            py,
            async move { fetcher.send(&url, &outgoing, &headers).await },
        )?
        .map(Response::from)
        .map_err(fetch_error)
    }

    /// GET that blocks the calling thread (with the GIL released).
    #[pyo3(signature = (url, headers=None))]
    fn get_blocking(
        &self,
        py: Python<'_>,
        url: String,
        headers: Option<Vec<(String, String)>>,
    ) -> PyResult<Response> {
        let headers = headers.unwrap_or_default();
        let fetcher = self.inner.clone();
        wait(py, async move { fetcher.get(&url, &headers).await })?
            .map(Response::from)
            .map_err(fetch_error)
    }
}

/// Runs `future` to completion with the GIL released, looking up every
/// tenth of a second to let Python handle signals. The request runs as a
/// task of the runtime and this thread only waits for it, so a signal
/// handler that raises (KeyboardInterrupt) always gets to run, and the
/// task is then aborted, which cancels the request. Waiting on the
/// request here instead left Ctrl-C with nothing to do while it was stuck
/// somewhere that never yields.
fn wait<F>(py: Python<'_>, future: F) -> PyResult<F::Output>
where
    F: std::future::Future + Send + 'static,
    F::Output: Send + 'static,
{
    let runtime = pyo3_async_runtimes::tokio::get_runtime();
    let mut task = runtime.spawn(future);
    loop {
        let slice = std::time::Duration::from_millis(100);
        let done = py.detach(|| {
            runtime.block_on(async { tokio::time::timeout(slice, &mut task).await.ok() })
        });
        match done {
            Some(Ok(output)) => return Ok(output),
            Some(Err(e)) if e.is_panic() => std::panic::resume_unwind(e.into_panic()),
            Some(Err(_)) => {
                return Err(pyo3::exceptions::PyRuntimeError::new_err(
                    "the request was cancelled",
                ));
            }
            None => {}
        }
        if let Err(e) = py.check_signals() {
            task.abort();
            return Err(e);
        }
    }
}

/// The request `send` describes: `kind` is "navigate" (with a referer,
/// following a link), "form" or "fetch".
fn outgoing(
    method: &str,
    kind: &str,
    body: Option<Vec<u8>>,
    content_type: Option<String>,
    referer: Option<String>,
) -> PyResult<netweir_core::Outgoing> {
    use netweir_core::Outgoing;
    Ok(match kind {
        "navigate" if method.eq_ignore_ascii_case("GET") && body.is_none() => match referer {
            Some(referer) => Outgoing::link(referer),
            None => Outgoing::navigate(),
        },
        "navigate" => {
            return Err(PyValueError::new_err(
                "a navigation is a GET without a body; send a form or a script's request",
            ));
        }
        "form" => Outgoing::form(body.unwrap_or_default(), content_type, referer),
        "fetch" => Outgoing::fetch(method, body, content_type, referer),
        other => {
            return Err(PyValueError::new_err(format!(
                "unknown kind of request {other:?}"
            )));
        }
    })
}

/// A response from its parts, as a worker process gets one, or as the
/// shell makes one for a page read from a file. `steps` is the JSON of
/// its steps' outcomes, if it had any.
#[pyfunction]
#[pyo3(signature = (url, status, version, headers, body, steps=None))]
pub(crate) fn _response(
    url: String,
    status: u16,
    version: &str,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
    steps: Option<&str>,
) -> PyResult<Response> {
    // Only these are ever made; anything else reads as HTTP/1.1.
    let version = [
        "HTTP/0.9", "HTTP/1.0", "HTTP/1.1", "HTTP/2", "HTTP/3", "browser", "file",
    ]
    .into_iter()
    .find(|v| *v == version)
    .unwrap_or("HTTP/1.1");
    let steps = match steps {
        None => Default::default(),
        Some(json) => serde_json::from_str::<Vec<serde_json::Value>>(json)
            .ok()
            .and_then(|list| {
                list.iter()
                    .map(netweir_browser::steps::Outcome::from_json)
                    .collect::<Option<Vec<_>>>()
            })
            .ok_or_else(|| PyValueError::new_err("steps isn't the JSON of steps' outcomes"))?
            .into(),
    };
    Ok(Response::from(netweir_core::Response {
        url,
        status,
        version,
        headers,
        body: body.into(),
        steps,
    }))
}

#[pyclass(frozen, module = "netweir")]
pub struct Response {
    inner: Arc<netweir_core::Response>,
    /// `steps` as Python has them, made once: a screenshot's bytes are
    /// copied out of Rust the first time, not on every read.
    steps: std::sync::OnceLock<Py<PyList>>,
}

impl Response {
    /// The response itself, for the crawl's rules.
    pub(crate) fn core(&self) -> &netweir_core::Response {
        &self.inner
    }
}

impl From<netweir_core::Response> for Response {
    fn from(r: netweir_core::Response) -> Response {
        Response {
            inner: Arc::new(r),
            steps: std::sync::OnceLock::new(),
        }
    }
}

#[pymethods]
impl Response {
    /// Pickled as its parts, so a page can go to a worker process.
    fn __reduce__<'py>(slf: &Bound<'py, Self>) -> PyResult<(Bound<'py, PyAny>, Bound<'py, PyAny>)> {
        let py = slf.py();
        let r = &slf.get().inner;
        let rebuild = py.import("netweir._native")?.getattr("_response")?;
        let steps = (!r.steps.is_empty()).then(|| {
            serde_json::Value::Array(r.steps.iter().map(|o| o.to_json()).collect()).to_string()
        });
        let parts = (
            r.url.clone(),
            r.status,
            r.version,
            r.headers.clone(),
            PyBytes::new(py, &r.body),
            steps,
        )
            .into_pyobject(py)?
            .into_any();
        Ok((rebuild, parts))
    }

    /// How each of its request's steps went, for a page Chrome rendered;
    /// empty for any other.
    #[getter]
    fn steps<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyList>> {
        if let Some(made) = self.steps.get() {
            return Ok(made.bind(py).clone());
        }
        let made = crate::browser::outcomes_py(py, &self.inner.steps)?.unbind();
        Ok(self.steps.get_or_init(|| made).bind(py).clone())
    }

    #[getter]
    fn url(&self) -> &str {
        &self.inner.url
    }

    #[getter]
    fn status(&self) -> u16 {
        self.inner.status
    }

    #[getter]
    fn version(&self) -> &'static str {
        self.inner.version
    }

    /// (name, value) pairs in the order received; names are lowercase.
    #[getter]
    fn headers(&self) -> Vec<(String, String)> {
        self.inner.headers.clone()
    }

    #[getter]
    fn body<'py>(&self, py: Python<'py>) -> Bound<'py, PyBytes> {
        PyBytes::new(py, &self.inner.body)
    }

    /// What the response means: (outcome, vendor, kind, retry_after,
    /// price). outcome is "ok", "blocked", "throttled", "payment_required"
    /// or "http_error"; vendor and kind are set for a block, retry_after
    /// (seconds) for throttling and price for a 402.
    #[allow(clippy::type_complexity)]
    fn classify(
        &self,
    ) -> (
        &'static str,
        Option<String>,
        Option<&'static str>,
        Option<f64>,
        Option<String>,
    ) {
        let outcome = classify(&self.inner);
        let name = outcome.name();
        match outcome {
            Outcome::Blocked { vendor, kind } => {
                (name, Some(vendor), Some(kind.as_str()), None, None)
            }
            Outcome::Throttled { retry_after } => {
                (name, None, None, retry_after.map(|d| d.as_secs_f64()), None)
            }
            Outcome::PaymentRequired { price } => (name, None, None, None, price),
            Outcome::Ok | Outcome::HttpError(_) => (name, None, None, None, None),
        }
    }

    /// The body decoded the way a browser would pick the encoding.
    fn text(&self, py: Python<'_>) -> String {
        let r = self.inner.clone();
        py.detach(move || r.text().into_owned())
    }

    /// Decodes and parses the body; returns the document's root node.
    /// XML (by its Content-Type, or its start when that says nothing) is
    /// parsed as XML, anything else as HTML; `type` says which instead.
    /// With `recover`, XML that isn't well-formed is repaired where it can
    /// be, and a warning says what was.
    #[pyo3(signature = (timeout=None, r#type=None, recover=false))]
    fn parse(
        &self,
        py: Python<'_>,
        timeout: Option<f64>,
        r#type: Option<&str>,
        recover: bool,
    ) -> PyResult<Node> {
        let (node, message) = self._parse_quietly(py, timeout, r#type, recover)?;
        if let Some(message) = message {
            py.import("logging")?
                .call_method1("getLogger", ("netweir",))?
                .call_method1("warning", ("%s", message))?;
        }
        Ok(node)
    }

    /// `parse()`, giving back what its warning would say (None if
    /// nothing was repaired) for the caller to log, rather than logging
    /// it: Page.root logs it once its lock is let go.
    #[pyo3(signature = (timeout=None, r#type=None, recover=false))]
    fn _parse_quietly(
        &self,
        py: Python<'_>,
        timeout: Option<f64>,
        r#type: Option<&str>,
        recover: bool,
    ) -> PyResult<(Node, Option<String>)> {
        let r = self.inner.clone();
        let budget = crate::budget(timeout)?;
        let named = crate::Markup::named(r#type)?;
        let (doc, repairs) = py
            .detach(move || {
                let text = r.text();
                let markup =
                    named.unwrap_or_else(|| crate::Markup::of(r.header("content-type"), &text));
                crate::parse_markup(&text, markup, budget, recover)
            })
            .map_err(|e| e.into_py(py))?;
        let message = crate::repair_message(Some(&self.inner.url), &repairs);
        Ok((Node::root_of(Arc::new(doc)), message))
    }

    /// What `parse()` reads the body as by default: "xml" or "html".
    #[getter]
    fn markup(&self, py: Python<'_>) -> &'static str {
        let r = self.inner.clone();
        let markup = py.detach(move || crate::Markup::of(r.header("content-type"), &r.text()));
        match markup {
            crate::Markup::Xml => "xml",
            crate::Markup::Html => "html",
        }
    }

    /// The encoding `text()` decodes the body with, by name ("UTF-8",
    /// "windows-1252").
    #[getter]
    fn encoding(&self) -> &'static str {
        self.inner.encoding()
    }
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_class::<Fetcher>()?;
    m.add_class::<Response>()?;
    m.add_function(wrap_pyfunction!(_response, m)?)?;
    m.add_function(wrap_pyfunction!(_auth_domain, m)?)?;
    Ok(())
}
