"""List the originals that have a newer version, and prepare the updates that you choose.

Usage:
    python scripts/updates            list the updates and ask which ones to prepare
    python scripts/updates NAME...    prepare the updates of these packages, or of `all`

This changes no package. It writes target/updates/<package>/TASK.md, and UPDATING.md explains how to go on from there.
"""

from __future__ import annotations

import sys

from originals import Update, find_updates
from task import prepare


def show(updates: list[Update]) -> None:
    rows = [("", "Tool", "Ours", "Newest", "Released", "")]
    rows += [
        (str(number), update.package, update.old, update.new, f"{update.released:%Y-%m-%d}", update.note)
        for number, update in enumerate(updates, 1)
    ]
    widths = [max(map(len, column)) for column in zip(*rows)]
    print()
    for row in rows:
        print("  ".join(cell.ljust(width) for cell, width in zip(row, widths)).rstrip())
    print()


def ask() -> list[str]:
    """Ask for a choice, or explain how to give one when nobody is at the keyboard."""
    try:
        if sys.stdin.isatty():
            return input("Which ones? Numbers or names, 'all', or Enter for none: ").replace(",", " ").split()
    except EOFError:
        print()
    print("Prepare some of them with: python scripts/updates NAME...")
    return []


def choose(updates: list[Update], words: list[str]) -> list[Update]:
    """Return the updates with these numbers or names, or all of them for the word `all`."""
    if words == ["all"]:
        return updates
    known = {str(number): update for number, update in enumerate(updates, 1)}
    known |= {update.package: update for update in updates}
    if unknown := [word for word in words if word not in known]:
        sys.exit(f"No update for: {', '.join(unknown)}")
    return list(dict.fromkeys(known[word] for word in words))


def main() -> None:
    words = sys.argv[1:]
    updates, checked = find_updates()
    print(f"Checked {checked} tools, {len(updates)} with an update.")
    if updates and not words:
        show(updates)
        words = ask()
    for update in choose(updates, words):
        print(f"Prepared {update.package}: {prepare(update)}")


if __name__ == "__main__":
    main()
