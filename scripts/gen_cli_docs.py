# SPDX-License-Identifier: AGPL-3.0-only
# Copyright 2026 James Conway and the Netweir contributors
"""Writes the CLI reference: docs/cli-<command>.md, one page per `netweir`
command, from the parser itself (netweir._cli.build_parser), so a page can't
drift from the options it describes. tests/test_cli_docs.py fails when a page
is out of date.

Each page keeps a hand-written part between the HAND markers (examples, how
it works); everything else is rewritten.

    python scripts/gen_cli_docs.py
"""

from __future__ import annotations

import argparse
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "python"))

from netweir._cli import build_parser  # noqa: E402

HAND_START = "<!-- hand-written: kept when the page is regenerated -->"
HAND_END = "<!-- end of hand-written part -->"

#: The guide that covers each command in full, linked from a new page.
GUIDES = {
    "crawl": ("Crawling", "crawling.md#running"),
    "queue": ("One crawl, many machines", "distributed.md"),
    "fetch": ("Trying a page", "shell.md"),
    "extract": ("Trying a page", "shell.md#extract"),
    "view": ("Trying a page", "shell.md"),
    "shell": ("Trying a page", "shell.md"),
    "install": ("Browser", "browser.md"),
    "serve": ("Running spiders as a service", "serve.md"),
    "mcp": ("Netweir for AI agents", "mcp.md"),
    "startproject": ("Projects", "project.md"),
    "genspider": ("Projects", "project.md"),
    "list": ("Projects", "project.md"),
    "check": ("Projects", "project.md"),
    "parse": ("Projects", "project.md"),
    "version": ("Projects", "project.md"),
}


def _subparsers(parser: argparse.ArgumentParser) -> argparse._SubParsersAction:
    return next(a for a in parser._actions if isinstance(a, argparse._SubParsersAction))


def commands(parser: argparse.ArgumentParser | None = None) -> list[str]:
    """Every command, by its own name (aliases left out), in the parser's order."""
    action = _subparsers(parser or build_parser())
    return [choice.dest for choice in action._choices_actions]


def subparser(parser: argparse.ArgumentParser, command: str) -> argparse.ArgumentParser:
    return _subparsers(parser).choices[command]


def _aliases(parser: argparse.ArgumentParser, command: str) -> list[str]:
    choices = _subparsers(parser).choices
    sub = choices[command]
    return [name for name, p in choices.items() if p is sub and name != command]


def _cell(text: str) -> str:
    return text.replace("|", "\\|").replace("\n", " ")


def _help(action: argparse.Action) -> str:
    if not action.help or action.help == argparse.SUPPRESS:
        return ""
    # As `netweir <command> --help` prints it: lowercase, no full stop.
    return action.help % {**vars(action), "prog": "netweir"} if "%" in action.help else action.help


def _value(action: argparse.Action) -> str:
    if action.nargs == 0:
        return ""
    if not action.option_strings:
        # A positional's name as the usage line shows it.
        return action.metavar or action.dest
    if action.choices:
        return "{" + ",".join(map(str, action.choices)) + "}"
    metavar = action.metavar or action.dest.upper()
    return metavar if isinstance(metavar, str) else " ".join(metavar)


def _default(action: argparse.Action) -> str:
    default = action.default
    if default in (None, False, [], argparse.SUPPRESS) or action.nargs == 0:
        return ""
    return f"`{default}`"


def _usage(sub: argparse.ArgumentParser) -> str:
    # A fixed width, so the page doesn't depend on the terminal it was made in.
    formatter = argparse.HelpFormatter(sub.prog, width=80)
    formatter.add_usage(sub.usage, sub._actions, sub._mutually_exclusive_groups, prefix="")
    return formatter.format_help().strip()


def _hand(existing: str, command: str) -> str:
    if HAND_START in existing and HAND_END in existing:
        return existing.split(HAND_START, 1)[1].split(HAND_END, 1)[0].strip("\n")
    title, link = GUIDES[command]
    return f"[{title}]({link}) covers `netweir {command}` in full, with examples."


def render(command: str, existing: str = "", parser: argparse.ArgumentParser | None = None) -> str:
    """The page for `netweir <command>`, keeping the hand-written part of `existing`."""
    parser = parser or build_parser()
    sub = subparser(parser, command)
    summary = next(c.help for c in _subparsers(parser)._choices_actions if c.dest == command) or ""
    lines = [f"# netweir {command}", ""]
    if summary:
        lines += [summary[0].upper() + summary[1:].rstrip(".") + ".", ""]
    aliases = _aliases(parser, command)
    if aliases:
        lines += ["Also " + ", ".join(f"`netweir {a}`" for a in aliases) + ".", ""]
    lines += ["## Usage", "", "```shell", _usage(sub), "```", ""]

    positionals = [a for a in sub._actions if not a.option_strings and a.help != argparse.SUPPRESS]
    if positionals:
        lines += ["## Arguments", "", "| Argument | What it is |", "|---|---|"]
        for a in positionals:
            choices = f" (one of {', '.join(f'`{c}`' for c in a.choices)})" if a.choices else ""
            lines.append(f"| `{_value(a)}` | {_cell(_help(a))}{choices} |")
        lines.append("")

    options = [
        a
        for a in sub._actions
        if a.option_strings
        and a.help != argparse.SUPPRESS
        and not isinstance(a, argparse._HelpAction)
    ]
    if options:
        lines += ["## Options", "", "| Option | Default | What it does |", "|---|---|---|"]
        for a in options:
            flag = ", ".join(f"`{o}`" for o in a.option_strings)
            value = _value(a)
            name = f"{flag} `{value}`" if value else flag
            lines.append(f"| {_cell(name)} | {_default(a)} | {_cell(_help(a))} |")
        lines.append("")

    lines += ["## More", "", HAND_START, _hand(existing, command), HAND_END, ""]
    return "\n".join(lines)


def main() -> None:
    for command in commands():
        path = ROOT / "docs" / f"cli-{command}.md"
        existing = path.read_text(encoding="utf-8") if path.exists() else ""
        page = render(command, existing)
        if page != existing:
            path.write_text(page, encoding="utf-8")
            print(f"wrote {path.relative_to(ROOT)}")


if __name__ == "__main__":
    main()
