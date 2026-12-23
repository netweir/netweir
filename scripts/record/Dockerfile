# Google Chrome and Firefox on Linux, with a display (Xvfb), their
# WebDriver servers and what record.py needs, for recording *-linux
# profiles. run.sh builds and uses it.
#
# CHROME_VERSION must be the version of Google Chrome's current stable
# .deb, which is what gets installed: it picks the matching chromedriver.
FROM debian:13@sha256:db311a288aef4e4e0a3c2c1de9a948150774c7a16ac449fc117c899faff8902c
ARG TARGETARCH
ARG CHROME_VERSION
ARG FIREFOX_VERSION
ARG GECKODRIVER_VERSION=0.37.1
RUN apt-get update && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends \
    ca-certificates curl unzip xz-utils bzip2 python3 openssl libnss3-tools xvfb xauth \
    libgtk-3-0t64 libasound2t64 libx11-xcb1 libdbus-glib-1-2 \
    fonts-liberation fonts-dejavu-core build-essential pkg-config git \
 && rm -rf /var/lib/apt/lists/*
ARG RUSTUP_VERSION=1.29.4
RUN case "$TARGETARCH" in \
      arm64) t=aarch64-unknown-linux-gnu s=62688ed6e38d7331725d3d7d6029811188350be85d74f07f6edf22929a8a9125 ;; \
      *) t=x86_64-unknown-linux-gnu s=dd881cd289f588cae10e098b675fe77e2dc66cba7246a2ef2381f33a0f363c13 ;; esac \
 && curl -sSfLo /tmp/rustup-init "https://static.rust-lang.org/rustup/archive/$RUSTUP_VERSION/$t/rustup-init" \
 && echo "$s  /tmp/rustup-init" | sha256sum -c - \
 && chmod +x /tmp/rustup-init && /tmp/rustup-init -y --profile minimal --default-toolchain stable && rm /tmp/rustup-init
ENV PATH=/root/.cargo/bin:$PATH
WORKDIR /opt
RUN case "$TARGETARCH" in arm64) c=linux-arm64 f=linux-aarch64 g=linux-aarch64 ;; *) c=linux64 f=linux-x86_64 g=linux64 ;; esac \
 && curl -sSfLo d.zip "https://storage.googleapis.com/chrome-for-testing-public/$CHROME_VERSION/$c/chromedriver-$c.zip" \
 && unzip -q d.zip && rm d.zip && mv "chromedriver-$c/chromedriver" /usr/local/bin/ \
 && curl -sSfL "https://archive.mozilla.org/pub/firefox/releases/$FIREFOX_VERSION/$f/en-US/firefox-$FIREFOX_VERSION.tar.xz" | tar -xJ \
 && curl -sSfL "https://github.com/mozilla/geckodriver/releases/download/v$GECKODRIVER_VERSION/geckodriver-v$GECKODRIVER_VERSION-$g.tar.gz" | tar -xz -C /usr/local/bin
RUN curl -sSfLo /tmp/chrome.deb "https://dl.google.com/linux/direct/google-chrome-stable_current_$TARGETARCH.deb" \
 && apt-get update && DEBIAN_FRONTEND=noninteractive apt-get install -y /tmp/chrome.deb \
 && rm -rf /tmp/chrome.deb /var/lib/apt/lists/* \
 && google-chrome --version | grep -qF "$CHROME_VERSION"
ENV CHROME=/usr/bin/google-chrome FIREFOX=/opt/firefox/firefox
