"""Compare the version that each package matches with the newest version of its original on PyPI."""

from __future__ import annotations

import json
import re
import sys
import urllib.request
from concurrent.futures import ThreadPoolExecutor
from dataclasses import dataclass
from datetime import datetime, timedelta, timezone
from pathlib import Path
from typing import Any

ROOT = Path(__file__).resolve().parents[2]
TOOLS = ROOT / "site" / "data" / "tools.json"
WAIT = timedelta(days=3)
ATTEMPTS = 3


@dataclass(frozen=True)
class Update:
    """A newer version of the library that a package replaces."""

    package: str
    original: str
    old: str
    new: str
    released: datetime
    old_python: str
    new_python: str
    changelog: str
    security: tuple[str, ...]

    @property
    def settled(self) -> bool:
        """Whether the release is old enough to trust, or fixes a security problem."""
        return bool(self.security) or datetime.now(timezone.utc) - self.released >= WAIT

    @property
    def note(self) -> str:
        if self.security:
            return f"fixes {', '.join(self.security)}"
        return "" if self.settled else f"very new, better wait until {self.released + WAIT:%Y-%m-%d}"


def download(url: str) -> bytes:
    problem = None
    for _ in range(ATTEMPTS):
        try:
            with urllib.request.urlopen(url, timeout=30) as response:
                return response.read()
        except OSError as error:
            problem = error
    sys.exit(f"{url}: {problem}")


def pypi(name: str, version: str = "") -> dict[str, Any]:
    """Return what PyPI knows about a version, or about the newest one."""
    return json.loads(download("/".join(filter(None, ["https://pypi.org/pypi", name, version, "json"]))))


def upload_time(release: dict[str, Any]) -> datetime:
    return min(datetime.fromisoformat(f"{file['upload_time']}+00:00") for file in release["urls"])


def changelog(info: dict[str, Any]) -> str:
    links = (info["project_urls"] or {}).items()
    found = (link for name, link in links if re.search("change|history|release", name, re.I))
    link = next(found, "")
    return link if re.fullmatch(r"https?://\S+", link) else f"https://pypi.org/project/{info['name']}/"


def find_update(tool: dict[str, Any]) -> Update | None:
    name, version = tool["replaces"], tool["originalVersion"]
    newest = pypi(name)
    if newest["info"]["version"] == version:
        return None
    ours = pypi(name, version)
    if upload_time(newest) <= upload_time(ours):
        return None
    return Update(
        package=tool["id"],
        original=name,
        old=version,
        new=newest["info"]["version"],
        released=upload_time(newest),
        old_python=ours["info"]["requires_python"] or "any",
        new_python=newest["info"]["requires_python"] or "any",
        changelog=changelog(newest["info"]),
        security=tuple(problem["id"] for problem in ours["vulnerabilities"]),
    )


def find_updates() -> tuple[list[Update], int]:
    """Return the updates by package name, and how many packages were checked."""
    tools = json.loads(TOOLS.read_text(encoding="utf-8"))["ours"]
    built = [tool for tool in tools if "originalVersion" in tool]
    with ThreadPoolExecutor(8) as pool:
        updates = [update for update in pool.map(find_update, built) if update]
    return sorted(updates, key=lambda update: update.package), len(built)
