# Contributing to Netweir

Thanks for wanting to help. Bug reports, a site Netweir can't get past, a
browser that's shipped a new version, a fix, a faster loop: all of it is
welcome, and most of it starts with an issue.

## Before you write code

Open an issue first for anything bigger than a small fix, so we can agree
on the shape before you spend an evening on it. For questions, use
[Discussions](https://github.com/netweir/netweir/discussions) rather than an
issue.

If an issue is labelled `good first issue`, it's small, self-contained and
I'll help you through it.

## Getting it running

You need Rust, a C compiler, CMake and [uv](https://docs.astral.sh/uv/).
Chrome is optional; without it the browser tests skip themselves.

```
git clone --recurse-submodules https://github.com/netweir/netweir
cd netweir
uv sync --group dev
uv run maturin develop --uv
```

After you change any Rust, run `uv run maturin develop --uv` again before
testing from Python.

If you set `RUSTFLAGS` yourself, it replaces the flags in
`.cargo/config.toml`, so add `--cfg pyo3_disable_reference_pool` to it.
Without that, threads on free-threaded Python barely scale, and
`tests/test_parse.py` fails to tell you
([docs/design/threads.md](docs/design/threads.md)).

## Checking your change

These are what CI runs, so running them first saves a round trip:

```
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --exclude netweir-py
uvx ruff check .
uvx ruff format .
uv run pytest
```

`netweir-py` is left out of `cargo test` because it's a Python extension
and only links inside Python; `pytest` covers it.

HTTP/3 (netweir-core's `http3` feature) builds only after NSS has, which
takes gyp-next and ninja (`pip install gyp-next ninja`) and a minute:

```
scripts/nss.sh
NSS_DIR=... NSS_PREBUILT=1 cargo test -p netweir-core --features http3 --test http3
```

with the two values the script prints.
[docs/design/http3.md](docs/design/http3.md) says why.

The wheels on PyPI have it. A build from source, `maturin develop` or
`pip install` from the source distribution, leaves it out unless asked,
so it needs no NSS; to put it in, run `scripts/nss.sh`, set the two
values, and build with the feature:

```
NSS_DIR=... NSS_PREBUILT=1 maturin develop --release --features http3
NSS_DIR=... NSS_PREBUILT=1 pip install netweir --no-binary netweir \
  --config-settings build-args="--features http3"
```

A bug fix comes with the test that would have caught it. A new feature
comes with tests and, if you can use it from Python, a line in
[docs/](docs/README.md).

## Reproducing a release

Two builds of the same commit give the same wheel, byte for byte, once
their timestamps are pinned to the commit's, as the release workflow
does. Releases build with the `http3` feature, so NSS comes first
(`scripts/nss.sh`, with the two values it prints):

```
SOURCE_DATE_EPOCH=$(git log -1 --format=%ct) NSS_DIR=... NSS_PREBUILT=1 \
  uv run maturin build --release --features http3
```

Build on the same platform and Rust toolchain as the release you're
checking, and from a checkout at the same path: BoringSSL's C code
records where its source files were, so a build from another folder
differs in those strings. The `reproducible` workflow builds the Linux
x86-64 wheels twice every week and fails if they differ.

## The one hard rule: write it yourself

Netweir is clean-room. Please don't copy code, or translate it line by line,
from another scraping library or browser automation tool, however
permissive its licence. Depending on a published crate or package without
modifying it is fine; vendoring or pasting its source isn't. If you learnt
how something works from reading another project, say so in the pull
request and write your own version from the idea, not the text.

Browser profiles are the same: they come from captures of the real browser,
made with `netweir-fingerprint`'s capture tool, never from another
library's tables. The capture goes in `profiles/` beside the profile.
`scripts/record/` drives a real Chrome or Firefox through every scenario
the tests replay and writes those files: `record.py` records one scenario,
`trim.py` keeps the requests the last version's files have, and `run.sh`
does the recording on Linux in a container.

## Commits and pull requests

Commit subjects take a conventional prefix and describe the problem rather
than the action, in 72 characters or fewer:

```
fix(fetch): a redirect to another port lost the session's cookies
feat(profiles): requests could look like Chrome or Firefox, never Safari
```

The body, wrapped at 72 columns, says what was wrong and what changed.

Keep a pull request to one change. The template will ask what it fixes and
how you tested it.

## How review works

Every pull request is read in full before it merges, the maintainers' own
included, and it needs an approving review from the maintainer who didn't
write it ([GOVERNANCE.md](GOVERNANCE.md)). A reviewer checks, in this
order:

1. **It's right.** It does what the browser it copies does, from a
   recording or the browser's source, and a test shows it: one that fails
   without the change.
2. **It doesn't give Netweir away.** Nothing new a site could tell apart
   from the profile's browser: headers, TLS, HTTP/2 and HTTP/3 stay as
   recorded, and the fingerprint tests still pass against every recording.
3. **It's safe.** No new `unsafe` outside the crates that already allow
   it, nothing that writes secrets such as proxy logins where others can
   read them, and nothing a hostile page can make crash or stall. Anything
   like that is a security question (see [SECURITY.md](SECURITY.md)).
4. **It's documented.** The docs for anything users can see change in the
   same pull request, and the README if a claim there changes.
5. **It's tidy.** CI is green: formatting, clippy, cargo-deny and the tests
   on Linux, macOS and Windows.

A pull request merges once all of that holds and every review thread is
resolved. If a contributor and reviewer disagree, the reasoning goes in the
thread and the maintainers decide, as GOVERNANCE.md describes.

## The contributor licence agreement

Netweir is AGPL-3.0, and it's also offered under a commercial licence to
companies that can't use AGPL code. That only works if every line can be
licensed both ways, so before your first pull request is merged you'll be
asked to agree to the [CLA](CLA.md). You keep the copyright in your work;
the CLA gives me the right to license it under the AGPL and commercially.

A check on your pull request will ask you to post one comment:

> I have read the CLA and I agree to it.

You only do this once.

## Being decent

Everyone taking part agrees to the [Code of Conduct](CODE_OF_CONDUCT.md).

## Security

Please don't open a public issue for a security problem. See
[SECURITY.md](SECURITY.md).
