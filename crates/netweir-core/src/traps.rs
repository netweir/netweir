// SPDX-License-Identifier: AGPL-3.0-only
// Copyright 2026 James Conway and the Netweir contributors
//! URLs that lead a crawler in circles.

/// The longest run of segments [`repeats`] looks for. Traps repeat a short
/// relative link's few segments; a run of 17 or more, three times over, is
/// a path of over 50 segments no site's links lead to by accident.
pub const LONGEST_RUN: usize = 16;

/// Whether `path` repeats the same run of segments in a row, the mark of
/// relative links that keep resolving one level deeper into the same pages:
/// a run of two or more segments three times (`/x/y/x/y/x/y`), or a single
/// segment four times (`/a/a/a/a`). One segment three times is a real shape
/// too often to refuse: dates (`/01/01/01`), sharded files (`/1/1/1/x.jpg`).
///
/// Runs of up to [`LONGEST_RUN`] segments are looked for, which keeps the
/// time linear in the path's length: a page can link to a path of a million
/// segments, and every run length up to a third of that made it quadratic.
pub fn repeats(path: &str) -> bool {
    let segments: Vec<&str> = path.split('/').filter(|s| !s.is_empty()).collect();
    let n = segments.len();
    for len in 1..=(n / 3).min(LONGEST_RUN) {
        let times = if len == 1 { 4 } else { 3 };
        if len * times > n {
            continue;
        }
        for start in 0..=n - len * times {
            let group = &segments[start..start + len];
            if (1..times).all(|k| group == &segments[start + k * len..start + (k + 1) * len]) {
                return true;
            }
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::repeats;

    #[test]
    fn three_in_a_row_is_a_trap() {
        for path in [
            "/a/a/a/a",
            "/x/y/x/y/x/y/page",
            "/shop/c/d/e/c/d/e/c/d/e",
            "/1/2/2/2/2/3",
        ] {
            assert!(repeats(path), "{path}");
        }
    }

    #[test]
    fn a_path_of_a_million_segments_takes_linear_time() {
        // Every segment different, as a hostile page would make it: every
        // run length up to a third of the path used to be tried.
        let path: String = (0..1_000_000).map(|i| format!("/{i}")).collect();
        let started = std::time::Instant::now();
        assert!(!repeats(&path));
        assert!(started.elapsed() < std::time::Duration::from_secs(5));
    }

    #[test]
    fn a_run_longer_than_the_longest_looked_for_is_let_through() {
        let run: String = (0..=super::LONGEST_RUN).map(|i| format!("/s{i}")).collect();
        assert!(!repeats(&run.repeat(3)));
        let run: String = (0..super::LONGEST_RUN).map(|i| format!("/s{i}")).collect();
        assert!(repeats(&run.repeat(3)));
    }

    #[test]
    fn ordinary_paths_are_not() {
        for path in [
            "/",
            "",
            "/a/a",
            "/x/y/x/y/page",
            "/2024/10/10/story",
            "/a/b/a/c/a",
            "/catalogue/page-1/page-1",
            // Real shapes with one segment three times: dates, sharded
            // assets, letter indexes, language paths.
            "/01/01/01/story",
            "/images/1/1/1/photo.jpg",
            "/dictionary/a/a/a",
            "/en/en/en",
        ] {
            assert!(!repeats(path), "{path}");
        }
    }
}
