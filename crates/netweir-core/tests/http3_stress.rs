#![cfg(feature = "http3")]
// SPDX-License-Identifier: AGPL-3.0-only
// Copyright 2026 James Conway and the Netweir contributors
//! Many requests at once on one client, for each browser's HTTP/3 stack,
//! with some cancelled part way and some to a server that never answers.
//! netweir 0.12.0 could freeze a Chrome client's requests for good on two
//! locks taken in opposite orders. The route state is one ranked lock now
//! (src/rank.rs), and this crate's tests panic the moment a lock is taken
//! out of order, so a task that panics fails this test, and a run that
//! doesn't finish in time fails it too.

use std::sync::Arc;
use std::time::Duration;

use netweir_core::{FetchOptions, Fetcher, Profile};
use netweir_fingerprint::Server;

/// A TCP port that takes connections and never answers.
fn silent_tcp() -> u16 {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    std::thread::spawn(move || {
        let mut held = Vec::new();
        for stream in listener.incoming().flatten() {
            held.push(stream);
        }
    });
    port
}

async fn hammer(profile: &str) {
    let mut servers = Vec::new();
    for _ in 0..3 {
        servers.push(Server::start_h3(0, None).await.unwrap());
    }
    let mut origins: Vec<String> = servers
        .iter()
        .map(|s| format!("https://localhost:{}", s.port))
        .collect();
    origins.push(format!("https://127.0.0.1:{}", silent_tcp()));
    let mut options = FetchOptions::new(Profile::named(profile).unwrap());
    options.verify_certificates = false;
    options.timeout = Duration::from_millis(1500);
    let fetcher = Arc::new(Fetcher::new(options).unwrap());
    let origins = Arc::new(origins);
    let tasks: Vec<_> = (0..64)
        .map(|task| {
            let (fetcher, origins) = (fetcher.clone(), origins.clone());
            tokio::spawn(async move {
                for n in 0..12 {
                    let url = format!("{}/{task}/{n}", origins[(task + n) % origins.len()]);
                    // Every third request is given up part way.
                    if (task + n) % 3 == 0 {
                        let cut = Duration::from_millis(((task * 7 + n * 13) % 40) as u64);
                        let _ = tokio::time::timeout(cut, fetcher.get(&url, &[])).await;
                    } else {
                        let _ = fetcher.get(&url, &[]).await;
                    }
                }
            })
        })
        .collect();
    let all = async {
        let mut outcomes = Vec::new();
        for task in tasks {
            outcomes.push(task.await);
        }
        outcomes
    };
    let done = tokio::time::timeout(Duration::from_secs(60), all)
        .await
        .unwrap_or_else(|_| panic!("{profile}: requests still running after 60 s"));
    for (task, outcome) in done.into_iter().enumerate() {
        if let Err(e) = outcome {
            panic!("{profile}: task {task} panicked: {e}");
        }
    }
    drop(servers);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_chrome_client_shared_by_many_requests_never_stalls() {
    hammer("chrome-158-macos").await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_firefox_client_shared_by_many_requests_never_stalls() {
    hammer("firefox-162-macos").await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_safari_client_shared_by_many_requests_never_stalls() {
    hammer("safari-27-macos").await;
}
