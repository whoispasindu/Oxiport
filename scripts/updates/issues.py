"""Keep one open GitHub issue for each package whose original has a newer version.

Usage: python scripts/updates/issues.py [--dry-run]

The daily Updates workflow runs this. It needs the `gh` command, signed in.
"""

from __future__ import annotations

import json
import subprocess
import sys

from originals import Update, find_updates

LABEL = "update"


def gh(*args: str) -> str:
    return subprocess.run(["gh", *args], check=True, stdout=subprocess.PIPE, encoding="utf-8").stdout


def open_issues() -> dict[str, tuple[str, str]]:
    """Map each package to the number and the title of its open issue."""
    found = json.loads(gh("issue", "list", "--label", LABEL, "--limit", "500", "--json", "number,title"))
    return {issue["title"].split()[1]: (str(issue["number"]), issue["title"]) for issue in found}


def body(update: Update) -> str:
    security = f"\n- Security: {update.note}" if update.security else ""
    return f"""{update.original} {update.new} is out since {update.released:%Y-%m-%d}. \
oxiport-{update.package} still matches {update.old}.

- Changelog: {update.changelog}{security}

Run `python scripts/updates {update.package}` and follow UPDATING.md. This issue closes by itself after the update.
"""


def commands(updates: list[Update], issues: dict[str, tuple[str, str]]) -> list[list[str]]:
    """Return the `gh` commands that bring the issues up to date."""
    result = []
    for update in updates:
        number, current = issues.get(update.package, ("", ""))
        title = f"Update {update.package} to {update.new}"
        if update.settled and title != current:
            action = ["edit", number] if number else ["create", "--label", LABEL]
            result.append(["issue", *action, "--title", title, "--body", body(update)])
    done = issues.keys() - {update.package for update in updates}
    return result + [["issue", "close", issues[package][0]] for package in sorted(done)]


def main() -> None:
    dry_run = "--dry-run" in sys.argv
    updates, _ = find_updates()
    if not dry_run:
        gh("label", "create", LABEL, "--force", "--description", "The original has a newer version")
    for command in commands(updates, open_issues()):
        print("gh", *command)
        if not dry_run:
            gh(*command)


if __name__ == "__main__":
    main()
