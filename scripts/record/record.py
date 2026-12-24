# SPDX-License-Identifier: AGPL-3.0-only
# Copyright 2026 James Conway and the Netweir contributors
"""Records one scenario of a profile: starts netweir-fingerprint's capture
server, drives a fresh instance of the real browser through it over
WebDriver, and writes what the server saw as a JSON list.

    python3 scripts/record/record.py BROWSER SCENARIO OUT.json [RUNS]

BROWSER is chrome or firefox. SCENARIO is one of nav, nav1, post, post1,
image, image1, auth, auth1, authh3, h3, zrtt, zrttq, qpack, qpacku,
qpack1m; a trailing 1 is HTTP/1.1. Each run is a fresh profile. Then
trim.py writes the profile's files from what this wrote.

RUNS is 1 unless given. Record h3 with 5 and zrtt with 3, as every
profile's were: netweir-fingerprint's tests/recordings.rs wants at least
10 HTTP/3 connections in a profile's h3 recording, and the 0-RTT tests
and docs/design/http3.md go by three runs that each resumed.

Build the server first (cargo build -p netweir-fingerprint --bin capture).
The browsers and drivers are found from these, with the default:

    NETWEIR_CAPTURE  target/debug/capture
    CHROME           Google Chrome where macOS installs it
    CHROMEDRIVER     chromedriver on PATH (the browser's own version)
    FIREFOX          Firefox where macOS installs it
    GECKODRIVER      geckodriver on PATH
    CERTUTIL         certutil on PATH

Firefox needs NSS's certutil to trust the server's certificate. On
Windows, point CERTUTIL at NSS's certutil.exe: the certutil.exe Windows
ships is a different tool. On Linux, run.sh does it all in a container
(see Dockerfile).
"""

import base64
import hashlib
import json
import os
import shutil
import subprocess
import sys
import tempfile
import time
import urllib.request

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
CAPTURE = os.environ.get("NETWEIR_CAPTURE", os.path.join(ROOT, "target/debug/capture"))
CHROMEDRIVER = os.environ.get("CHROMEDRIVER", "chromedriver")
CHROME = os.environ.get("CHROME", "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome")
FIREFOX = os.environ.get("FIREFOX", "/Applications/Firefox.app/Contents/MacOS/firefox")
GECKODRIVER = os.environ.get("GECKODRIVER", "geckodriver")
CERTUTIL = os.environ.get("CERTUTIL", "certutil")
home = os.environ.get("NETWEIR_HOME", os.path.expanduser("~/.netweir"))
CERT = os.path.join(home, "capture", "cert.pem")

browser, scenario, out = sys.argv[1], sys.argv[2], sys.argv[3]
runs = int(sys.argv[4]) if len(sys.argv) > 4 else 1

http1 = scenario.endswith("1") and scenario not in ("qpack1m",)
h3 = scenario in ("authh3", "h3", "zrtt", "zrttq", "qpack", "qpacku", "qpack1m")
port = 8453 if h3 else ((8444 if browser == "firefox" else 8445) if http1 else 8443)
server_args = [str(port)]
if http1:
    server_args.append("--http1")
if h3:
    server_args.append("--h3")
if scenario in ("zrtt", "zrttq"):
    server_args += ["--early"]
if browser == "chrome" and scenario in ("zrtt", "zrttq", "qpack", "qpacku", "qpack1m"):
    server_args += ["--hold-ms", "50"]
qpack = {"zrttq": "65536,100", "qpack": "65536,100", "qpacku": "65536,0", "qpack1m": "1048576,100"}
if scenario in qpack:
    server_args += ["--qpack", qpack[scenario]]
base = f"https://localhost:{port}"


def spki_hash():
    pub = subprocess.run(
        ["openssl", "x509", "-in", CERT, "-pubkey", "-noout"], capture_output=True, check=True
    ).stdout
    der = subprocess.run(
        ["openssl", "pkey", "-pubin", "-outform", "der"], input=pub, capture_output=True, check=True
    ).stdout
    return base64.b64encode(hashlib.sha256(der).digest()).decode()


def call(driver, method, path, body=None, timeout=120):
    data = json.dumps(body).encode() if body is not None else None
    req = urllib.request.Request(
        driver + path, data=data, method=method, headers={"Content-Type": "application/json"}
    )
    with urllib.request.urlopen(req, timeout=timeout) as r:
        return json.load(r)["value"]


def firefox_profile(tmp):
    prof = os.path.join(tmp, "profile")
    os.makedirs(prof)
    subprocess.run([CERTUTIL, "-N", "--empty-password", "-d", f"sql:{prof}"], check=True)
    subprocess.run(
        [CERTUTIL, "-A", "-d", f"sql:{prof}", "-n", "netweir-capture", "-t", "P,,", "-i", CERT],
        check=True,
    )
    prefs = {"network.http.http3.disable_when_third_party_roots_found": False}
    if scenario == "authh3":
        prefs["network.http.http3.alt-svc-mapping-for-testing"] = f"localhost;h3=:{port}"
    with open(os.path.join(prof, "user.js"), "w") as f:
        for k, v in prefs.items():
            f.write(f"user_pref({json.dumps(k)}, {json.dumps(v)});\n")
    return prof


def start_driver(tmp):
    dport = 9515 if browser == "chrome" else 4444
    if browser == "chrome":
        proc = subprocess.Popen(
            [CHROMEDRIVER, f"--port={dport}"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL
        )
        args = [f"--user-data-dir={tmp}/chrome", "--no-first-run", "--no-default-browser-check"]
        # Root in a container has no sandbox; it changes nothing on the wire.
        if hasattr(os, "geteuid") and os.geteuid() == 0:
            args.append("--no-sandbox")
        if h3:
            args += [
                f"--origin-to-force-quic-on=localhost:{port}",
                f"--ignore-certificate-errors-spki-list={spki_hash()}",
            ]
            if scenario == "h3":
                args.append("--host-resolver-rules=MAP localhost 127.0.0.1")
        caps = {
            "browserName": "chrome",
            "acceptInsecureCerts": True,
            "goog:chromeOptions": {"binary": CHROME, "args": args},
        }
    else:
        proc = subprocess.Popen(
            [GECKODRIVER, "--port", str(dport)],
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
        )
        caps = {
            "browserName": "firefox",
            "acceptInsecureCerts": True,
            "unhandledPromptBehavior": "accept",
            "moz:firefoxOptions": {
                "binary": FIREFOX,
                "args": ["-no-remote", "-profile", firefox_profile(tmp)],
            },
        }
    driver = f"http://127.0.0.1:{dport}"
    for _ in range(50):
        try:
            urllib.request.urlopen(driver + "/status", timeout=1)
            break
        except Exception:
            time.sleep(0.2)
    session = call(driver, "POST", "/session", {"capabilities": {"alwaysMatch": caps}})["sessionId"]
    return proc, driver, f"/session/{session}"


def run_once():
    tmp = tempfile.mkdtemp(prefix="nwrec-")
    proc, driver, s = start_driver(tmp)

    def go(url, settle=2.5):
        try:
            call(driver, "POST", f"{s}/url", {"url": url})
        except Exception as e:
            print("go", url, e, file=sys.stderr)
        time.sleep(settle)

    def click_go():
        el = call(driver, "POST", f"{s}/element", {"using": "css selector", "value": "#go"})
        call(driver, "POST", f"{s}/element/{next(iter(el.values()))}/click", {})
        time.sleep(2.5)

    try:
        if scenario.startswith("nav"):
            go(f"{base}/?set=nw")
            go(f"{base}/")
            go(f"{base}/redirect?to=https://127.0.0.1:{port}/after&set=r")
            go(f"{base}/redirect?to=https://localhost:{port}/final&set=s")
        elif scenario.startswith("post"):
            go(f"{base}/?set=nw")
            go(f"{base}/form")
            click_go()
            go(f"{base}/fetch", 3)
            go(f"{base}/form-redirect")
            click_go()
            go(f"{base}/link")
            click_go()
        elif scenario.startswith("image"):
            go(f"{base}/image")
        elif scenario.startswith("auth"):
            go(f"https://ada:secret@localhost:{port}/auth", 7)
            if browser == "firefox" and scenario != "authh3":
                go(f"https://ada:secret@localhost:{port}/auth?again", 7)
        elif scenario == "h3":
            if browser == "firefox":
                go(f"{base}/?set=nw", 3)
            go(f"{base}/image", 3)
            go(f"{base}/close?code=256", 3)
            go(f"{base}/image", 3)
        elif scenario in ("zrtt", "zrttq"):
            go(f"{base}/zero-rtt", 22)
        elif scenario.startswith("qpack"):
            go(f"{base}/qpack", 14)
    finally:
        try:
            call(driver, "DELETE", s)
        except Exception as e:
            print("quit", e, file=sys.stderr)
        proc.terminate()
        proc.wait()
        shutil.rmtree(tmp, ignore_errors=True)


raw = out + ".raw"
with open(raw, "w") as f:
    server = subprocess.Popen([CAPTURE] + server_args, stdout=f, stderr=subprocess.DEVNULL)
    time.sleep(1.5)
    try:
        for _ in range(runs):
            run_once()
            time.sleep(2)
        time.sleep(3)
    finally:
        # The server writes each capture as it ends, so stopping it loses
        # nothing. terminate() works on Windows, where SIGINT can't be sent.
        server.terminate()
        server.wait()

with open(raw) as f:
    text = f.read()
dec, i, items = json.JSONDecoder(), 0, []
while i < len(text):
    while i < len(text) and text[i].isspace():
        i += 1
    if i >= len(text):
        break
    obj, i = dec.raw_decode(text, i)
    items.append(obj)
with open(out, "w") as f:
    json.dump(items, f, indent=2)
print(
    out,
    len(items),
    [(c["connection"], c["request"], c["protocol"], c["method"], c["path"][:40]) for c in items],
)
