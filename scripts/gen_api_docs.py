# SPDX-License-Identifier: AGPL-3.0-only
# Copyright 2026 James Conway and the Netweir contributors
"""Writes the Python API reference: docs/api-<area>.md, from the package
itself, so a page can't drift from the names it describes.

Every name in netweir.__all__ is on exactly one page (AREAS). Each gets its
signature and docstring; a class also gets its public methods and
properties. Native classes and functions (from netweir._native) take their
signatures from python/netweir/_native.pyi, where their parameters are
named. tests/test_api_docs.py fails when a page is out of date.

    python scripts/gen_api_docs.py
"""

from __future__ import annotations

import ast
import inspect
import re
import sys
from functools import cache
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "python"))

import netweir  # noqa: E402

#: Which page each public name is on, in the order the page lists them.
AREAS: dict[str, list[str]] = {
    "fetching": [
        "get", "post", "request", "Client", "Request", "Page", "Form", "submit", "File",
        "page_url", "FetchError", "Blocked", "__version__",
    ],
    "selecting": [
        "Node", "Selection", "parse", "css", "xpath", "jmespath", "js_data", "markdown",
        "clean_text", "chunks", "Chunk", "SelectorError", "XPathError", "XMLError", "ParseTimeout",
    ],
    "crawling": [
        "Spider", "Settings", "Follow", "Extract", "Item", "Route", "steps", "Stats", "Checks",
        "validate", "Queue", "QueueError", "Records", "export", "files", "images", "loader",
        "signals", "templates", "repair", "CSVFeedSpider", "XMLFeedSpider", "CloseSpider",
        "DontCloseSpider", "DropItem", "IgnoreRequest", "NotConfigured",
    ],
    "browser": [
        "browser", "Browser", "BrowserContext", "BrowserPage", "BrowserFrame", "BrowserRequest",
        "BrowserResponse", "BrowserDialog", "BrowserDownload", "devices", "BrowserError",
        "BrowserTimeout",
    ],
    "extraction": [
        "auto", "llm", "Article", "Price", "parse_price", "parse_date", "parse_availability",
        "parse_gtin", "parse_rating", "parse_salary",
    ],
}  # fmt: skip

TITLES = {
    "fetching": "Fetching",
    "selecting": "Selecting and reading pages",
    "crawling": "Crawling",
    "browser": "Browser",
    "extraction": "Extraction",
}

#: For the few public names that are data, not code, and so have no docstring.
NOTES = {
    "__version__": "The installed Netweir's version, as a string.",
    "devices": "The phones, tablets and screens `new_page(device=...)` and "
    "`new_context(device=...)` accept, by name, with the viewport, scale and "
    "user agent each sets.",
}

GUIDES = {
    "fetching": "fetching.md",
    "selecting": "selecting.md",
    "crawling": "crawling.md",
    "browser": "browser.md",
    "extraction": "extraction.md",
}


@cache
def _stub() -> dict[str, list[str]]:
    """Signatures from _native.pyi: "Class.method" or "function" -> each
    overload's "(params) -> returns", in the stub's order."""
    tree = ast.parse((ROOT / "python" / "netweir" / "_native.pyi").read_text(encoding="utf-8"))
    out: dict[str, list[str]] = {}

    def sig(fn: ast.FunctionDef | ast.AsyncFunctionDef) -> str:
        returns = f" -> {ast.unparse(fn.returns)}" if fn.returns else ""
        return f"({ast.unparse(fn.args)}){returns}"

    for node in tree.body:
        if isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef)):
            out.setdefault(node.name, []).append(sig(node))
        elif isinstance(node, ast.ClassDef):
            for member in node.body:
                if isinstance(member, (ast.FunctionDef, ast.AsyncFunctionDef)):
                    out.setdefault(f"{node.name}.{member.name}", []).append(sig(member))
    return out


def _native(obj: object) -> bool:
    return getattr(obj, "__module__", "") == "netweir._native" or type(obj).__name__ in (
        "builtin_function_or_method",
        "method_descriptor",
        "builtin_method",
    )


def _tidy(text: str) -> str:
    """A signature as a reader wants it: no self, and annotations unquoted
    (the package's `from __future__ import annotations` keeps them as strings)."""
    text = re.sub(r"\((self|cls)(, /)?(, )?", "(", text)
    text = re.sub(r": '([^']*)'", r": \1", text)
    # A default that only has a repr like <factory> or <object at 0x...>
    # isn't Python, and an address would change every run: show it as ...
    text = re.sub(r"= <[^>]*>", "= ...", text)
    return re.sub(r"-> '([^']*)'", r"-> \1", text)


def signatures(owner: object, name: str | None = None) -> list[str]:
    """Each signature of owner (or its member name): the stub's overloads when
    it's native, else what inspect reads from the Python."""
    obj = getattr(owner, name) if name else owner
    if isinstance(obj, property):
        obj = obj.fget
    key = f"{owner.__name__}.{name}" if name else getattr(owner, "__name__", "")
    stub = _stub()
    if (_native(owner) or _native(obj)) and key in stub:
        return [_tidy(s) for s in stub[key]]
    try:
        return [_tidy(str(inspect.signature(obj)))]
    except (TypeError, ValueError):
        return [_tidy(s) for s in stub.get(key, ["(*args, **kwargs)"])]


def signature(owner: object, name: str | None = None) -> str:
    """All of owner's signatures, one per line."""
    return "\n".join(signatures(owner, name))


def _block(prefix: str, sig: str) -> str:
    """A stub line, `def name(params) -> returns: ...`, its parameters one to
    a line when it's long. Valid Python, as tests/test_docs.py wants every
    python block to be."""
    line = f"{prefix}{sig}: ..."
    if len(line) <= 88:
        return line
    m = re.match(r"\((.*)\)( -> .*)?$", sig, re.S)
    if not m:
        return line
    params, depth, current = [], 0, ""
    for ch in m[1]:
        if ch in "([{":
            depth += 1
        elif ch in ")]}":
            depth -= 1
        if ch == "," and depth == 0:
            params.append(current.strip())
            current = ""
        else:
            current += ch
    if current.strip():
        params.append(current.strip())
    body = "".join(f"    {p},\n" for p in params)
    return f"{prefix}(\n{body}){m[2] or ''}: ..."


def describe(name: str) -> str:
    """The docstring of netweir.<name>, or its note when it's data."""
    if name in NOTES:
        return NOTES[name]
    obj = getattr(netweir, name)
    doc = inspect.getdoc(obj) or ""
    # A plain value (a dict, a str) would answer with its type's docstring.
    if not (inspect.isclass(obj) or inspect.ismodule(obj) or callable(obj)):
        return ""
    return doc


def _first_paragraph(doc: str) -> str:
    return doc.strip().split("\n\n", 1)[0].replace("\n", " ") if doc else ""


def _members(cls: type) -> list[tuple[str, object]]:
    """Public methods and properties a class defines or inherits from a Netweir class."""
    out = []
    for klass in cls.__mro__:
        if klass in (object, BaseException, Exception) or not getattr(
            klass, "__module__", ""
        ).startswith("netweir"):
            continue
        for member, value in vars(klass).items():
            if member.startswith("_") or any(member == seen for seen, _ in out):
                continue
            # A built-in type's method (dict.keys on a dict subclass) is
            # Python's, not Netweir's, and its docstring changes between
            # Python versions.
            if getattr(getattr(value, "__objclass__", None), "__module__", "") == "builtins":
                continue
            if (
                callable(value)
                or isinstance(value, (property, staticmethod, classmethod))
                or type(value).__name__
                in (
                    "getset_descriptor",
                    "member_descriptor",
                )
            ):
                out.append((member, value))
    return sorted(out)


def _entry(name: str) -> list[str]:
    obj = getattr(netweir, name)
    lines = [f"## `netweir.{name}`", ""]
    if inspect.ismodule(obj):
        lines += [describe(name), ""]
        public = [m for m in getattr(obj, "__all__", []) if not m.startswith("_")]
        if public:
            lines += ["Names in it: " + ", ".join(f"`{m}`" for m in public) + ".", ""]
        return lines
    if inspect.isclass(obj):
        if not issubclass(obj, BaseException):
            lines += [
                "```python",
                f"class {name}:",
                *[
                    "\n".join(f"    {line}" for line in _block("def __init__", s).split("\n"))
                    for s in signatures(obj)
                ],
                "```",
                "",
            ]
        lines += [describe(name), ""]
        if issubclass(obj, BaseException):
            bases = [b.__name__ for b in obj.__bases__]
            lines += [f"A subclass of {', '.join(f'`{b}`' for b in bases)}.", ""]
            return lines
        members = _members(obj)
        if members:
            lines += ["| Member | What it does |", "|---|---|"]
            for member, value in members:
                kind = (
                    "property" if not callable(value) or isinstance(value, property) else "method"
                )
                # The member's own docstring: inspect.getdoc would borrow an
                # overridden builtin's (dict.keys), which varies by Python version.
                own = getattr(
                    value.__func__ if isinstance(value, (staticmethod, classmethod)) else value,
                    "__doc__",
                    None,
                )
                doc = _first_paragraph(inspect.cleandoc(own) if isinstance(own, str) else "")
                shown = (
                    f"`{member}`"
                    if kind == "property"
                    else "<br>".join(f"`{member}{s}`" for s in signatures(obj, member))
                )
                lines.append(
                    f"| {shown.replace('|', chr(92) + '|')} | {doc.replace('|', chr(92) + '|')} |"
                )
            lines.append("")
        return lines
    if callable(obj):
        lines += [
            "```python",
            *[_block(f"def {name}", s) for s in signatures(obj)],
            "```",
            "",
            describe(name),
            "",
        ]
        return lines
    lines += [describe(name), ""]
    return lines


def render(area: str) -> str:
    """The page for one area."""
    title = TITLES[area]
    lines = [
        f"# Python API: {title}",
        "",
        f"Every public name in this part of `netweir`, generated from the package itself. "
        f"[The guide]({GUIDES[area]}) shows them at work.",
        "",
    ]
    for name in AREAS[area]:
        lines += _entry(name)
    return "\n".join(lines).rstrip("\n") + "\n"


def main() -> None:
    for area in AREAS:
        path = ROOT / "docs" / f"api-{area}.md"
        page = render(area)
        if not path.exists() or path.read_text(encoding="utf-8") != page:
            path.write_text(page, encoding="utf-8")
            print(f"wrote {path.relative_to(ROOT)}")


if __name__ == "__main__":
    main()
