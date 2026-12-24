#![cfg(feature = "http3")]
// SPDX-License-Identifier: AGPL-3.0-only
// Copyright 2026 James Conway and the Netweir contributors
//! A request ends at its timeout wherever it's waiting: for TCP, for TLS,
//! for an HTTPS record, for a QUIC handshake, or for the server a redirect
//! sent it to. Each server here takes what it's sent and never answers.

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, UdpSocket};
use std::time::{Duration, Instant};

use netweir_core::{FetchErrorKind, FetchOptions, Fetcher, Profile};

const LIMIT: Duration = Duration::from_millis(800);

/// A TCP port that takes connections and reads what comes, never
/// answering.
fn silent_tcp() -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            std::thread::spawn(move || {
                let mut buf = [0u8; 4096];
                while stream.read(&mut buf).is_ok_and(|n| n > 0) {}
            });
        }
    });
    port
}

/// A UDP port that takes datagrams and never answers.
fn silent_udp() -> u16 {
    let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
    let port = socket.local_addr().unwrap().port();
    std::thread::spawn(move || {
        let mut buf = [0u8; 2048];
        while socket.recv_from(&mut buf).is_ok() {}
    });
    port
}

/// A server that answers every request with a redirect to `to`.
fn redirecting(to: String) -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            let mut buf = [0u8; 4096];
            let _ = stream.read(&mut buf);
            let _ = write!(
                stream,
                "HTTP/1.1 302 Found\r\nLocation: {to}\r\nContent-Length: 0\r\n\r\n"
            );
        }
    });
    port
}

fn h3_record(port: u16) -> Vec<u8> {
    netweir_core::https_answer(
        "origin.test",
        &[(
            1,
            ".",
            &[(1, b"\x02h3".to_vec()), (3, port.to_be_bytes().to_vec())],
        )],
        300,
    )
}

fn options(profile: &str) -> FetchOptions {
    let mut options = FetchOptions::new(Profile::named(profile).unwrap());
    options.verify_certificates = false;
    options.timeout = LIMIT;
    options
}

/// Fetches `url` and checks it timed out, and soon after the limit.
async fn times_out(options: FetchOptions, url: &str, limits: u32) {
    let fetcher = Fetcher::new(options).unwrap();
    let started = Instant::now();
    let outcome = tokio::time::timeout(
        LIMIT * limits + Duration::from_secs(5),
        fetcher.get(url, &[]),
    )
    .await
    .expect("the request ran past its timeout");
    let took = started.elapsed();
    let err = outcome.expect_err("a server that never answers answered");
    assert_eq!(err.kind, FetchErrorKind::Timeout, "{err:?}");
    assert!(took >= LIMIT, "{took:?}");
    assert!(
        took < LIMIT * limits + Duration::from_millis(700),
        "{took:?}"
    );
}

#[tokio::test]
async fn a_server_that_never_answers_over_tcp() {
    times_out(
        options("chrome-158-macos"),
        &format!("http://127.0.0.1:{}/", silent_tcp()),
        1,
    )
    .await;
}

#[tokio::test]
async fn a_tls_handshake_that_never_finishes() {
    times_out(
        options("firefox-162-macos"),
        &format!("https://127.0.0.1:{}/", silent_tcp()),
        1,
    )
    .await;
}

#[tokio::test]
async fn an_https_record_that_never_comes() {
    // Firefox's Happy Eyeballs waits for the record; the resolver here
    // holds every answer a minute, and the origin never answers either.
    let mut options = options("firefox-162-macos");
    let port = silent_tcp();
    options.resolve = vec![(
        "origin.test".into(),
        SocketAddr::from(([127, 0, 0, 1], port)),
    )];
    options
        .https_records
        .insert(String::new(), b"60000".to_vec());
    options
        .https_records
        .insert("origin.test".into(), h3_record(silent_udp()));
    times_out(options, &format!("https://origin.test:{port}/"), 1).await;
}

#[tokio::test]
async fn a_quic_handshake_that_never_finishes() {
    for profile in ["firefox-162-macos", "chrome-158-macos"] {
        let mut options = options(profile);
        let port = silent_tcp();
        options.resolve = vec![(
            "origin.test".into(),
            SocketAddr::from(([127, 0, 0, 1], port)),
        )];
        options
            .https_records
            .insert("origin.test".into(), h3_record(silent_udp()));
        times_out(options, &format!("https://origin.test:{port}/"), 1).await;
    }
}

#[tokio::test]
async fn a_redirect_to_a_server_that_never_answers() {
    // Each redirect is a request of its own, with its own limit.
    let to = format!("http://127.0.0.1:{}/", silent_tcp());
    let from = redirecting(to);
    times_out(
        options("chrome-158-macos"),
        &format!("http://127.0.0.1:{from}/"),
        2,
    )
    .await;
}
