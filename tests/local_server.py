# SPDX-License-Identifier: AGPL-3.0-only
# Copyright 2026 James Conway and the Netweir contributors
"""A local HTTP server for tests, on 127.0.0.1 and, where the machine has
it, [::1] at the same port. Pages reach it as localhost too, which Windows
tries as ::1 first: with nothing listening there, every such request
started with a refused connection."""

import contextlib
import pathlib
import socket
import subprocess
import threading
from http.server import ThreadingHTTPServer


class _V6(ThreadingHTTPServer):
    address_family = socket.AF_INET6


def serve(handler):
    """Starts serving with `handler`; returns the servers, whose first one
    has the port. Each must be shut down, then closed."""
    servers = [ThreadingHTTPServer(("127.0.0.1", 0), handler)]
    # No IPv6 loopback here: localhost can only be 127.0.0.1.
    with contextlib.suppress(OSError):
        servers.append(_V6(("::1", servers[0].server_port), handler))
    for server in servers:
        threading.Thread(target=server.serve_forever, daemon=True).start()
    return servers


def socket_state():
    """The machine's sockets, pool memory and Chrome processes, as
    socket_state.ps1 next to this file reports them. Windows only."""
    script = pathlib.Path(__file__).with_name("socket_state.ps1")
    try:
        return subprocess.run(
            ["powershell", "-NoProfile", "-ExecutionPolicy", "Bypass", "-File", str(script)],
            capture_output=True,
            text=True,
            # PowerShell's start and the CIM queries took over 60 s on a busy
            # Windows runner; this only runs to explain a failure, or in its
            # own test, so waiting longer costs nothing.
            timeout=180,
        ).stdout
    except (OSError, subprocess.SubprocessError) as e:
        return f"couldn't read it: {e}"
