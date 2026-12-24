# SPDX-License-Identifier: AGPL-3.0-only
# Copyright 2026 James Conway and the Netweir contributors
"""Ctrl-C stops a blocking request that's still waiting."""

import os
import signal
import socket
import sys
import threading
import time

import pytest

import netweir


@pytest.fixture
def silent_port():
    # Takes connections and never answers.
    listener = socket.socket()
    listener.bind(("127.0.0.1", 0))
    listener.listen()
    held = []

    def accept():
        while True:
            try:
                conn, _ = listener.accept()
            except OSError:
                return
            held.append(conn)

    threading.Thread(target=accept, daemon=True).start()
    yield listener.getsockname()[1]
    listener.close()
    for conn in held:
        conn.close()


@pytest.mark.skipif(
    sys.platform == "win32", reason="SIGINT can't be sent to this process on Windows"
)
def test_ctrl_c_stops_a_request_that_never_gets_an_answer(silent_port):
    threading.Timer(0.5, os.kill, (os.getpid(), signal.SIGINT)).start()
    started = time.monotonic()
    with pytest.raises(KeyboardInterrupt):
        netweir.get(f"http://127.0.0.1:{silent_port}/", timeout=60)
    assert time.monotonic() - started < 1.5
