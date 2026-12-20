"""Decide what the Release workflow builds, and record a finished release.

Usage:
    python scripts/release.py plan      write packages=<json list> and publish=<true|false> to GITHUB_OUTPUT
    python scripts/release.py finish    tag each released package and mark it published on the website
"""

from __future__ import annotations

import json
import os
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
PACKAGES = ROOT / "packages"
TOOLS = ROOT / "site" / "data" / "tools.json"
RELEASE_FILES = {".github/workflows/release.yml", "scripts/release.py"}


def git(*args: str) -> str:
    return subprocess.run(["git", *args], cwd=ROOT, check=True, capture_output=True, encoding="utf-8").stdout


def version(package: str) -> str:
    found = {
        re.search(r'^version = "([^"]+)"$', (PACKAGES / package / name).read_text(encoding="utf-8"), re.M)
        for name in ("pyproject.toml", "Cargo.toml")
    }
    versions = {match.group(1) for match in found if match}
    if len(versions) != 1:
        sys.exit(f"{package}: pyproject.toml and Cargo.toml must have the same version")
    return versions.pop()


def all_packages() -> list[str]:
    return sorted(path.parent.name for path in PACKAGES.glob("*/pyproject.toml"))


def tag(package: str) -> str:
    return f"{package}-v{version(package)}"


def unreleased() -> list[str]:
    tags = set(git("tag", "--list").split())
    return [package for package in all_packages() if tag(package) not in tags]


def changed(base: str) -> list[str]:
    files = git("diff", "--name-only", f"{base}...HEAD").split()
    if RELEASE_FILES.intersection(files):
        return all_packages()
    names = {path.split("/")[1] for path in files if path.startswith("packages/") and path.count("/") > 1}
    return sorted(name for name in names if (PACKAGES / name / "pyproject.toml").is_file())


def plan() -> tuple[list[str], bool]:
    event = os.environ["GITHUB_EVENT_NAME"]
    if event == "workflow_dispatch":
        return [os.environ["INPUT_PACKAGE"]], False
    if event == "pull_request":
        return changed(os.environ["BASE_SHA"]), False
    if os.environ.get("GITHUB_REF_TYPE") == "tag":
        name = os.environ["GITHUB_REF_NAME"]
        package = name.rsplit("-v", 1)[0]
        if package not in all_packages() or tag(package) != name:
            sys.exit(f"{name} does not match the version of a package")
        return [package], True
    return unreleased(), True


def mark_published(package: str) -> bool:
    text = TOOLS.read_text(encoding="utf-8")
    pattern = rf'("package": "oxiport-{re.escape(package)}",\s*"published": )false'
    updated, count = re.subn(pattern, r"\1true", text)
    if count:
        TOOLS.write_text(updated, encoding="utf-8", newline="\n")
    return bool(count)


def finish(packages: list[str], commit: str) -> None:
    tags = set(git("tag", "--list").split())
    new_tags = [tag(package) for package in packages if tag(package) not in tags]
    for name in new_tags:
        git("tag", "-a", name, "-m", f"oxiport-{name.replace('-v', ' ', 1)}", commit)
    if new_tags:
        git("push", "origin", *new_tags)
    published = [package for package in packages if mark_published(package)]
    if published:
        git("commit", "-m", f"Show {', '.join(published)} as published", "--", str(TOOLS))
        git("pull", "--rebase", "origin", "main")
        git("push", "origin", "HEAD:main")


def main() -> None:
    command = sys.argv[1] if len(sys.argv) == 2 else ""
    if command == "plan":
        packages, publish = plan()
        for package in packages:
            if not re.fullmatch(r"[a-z0-9_-]+", package) or package not in all_packages():
                sys.exit(f"unknown package {package!r}")
            version(package)
        with open(os.environ["GITHUB_OUTPUT"], "a", encoding="utf-8") as output:
            output.write(f"packages={json.dumps(packages)}\npublish={str(publish).lower()}\n")
        print(f"packages={packages} publish={publish}")
    elif command == "finish":
        finish(json.loads(os.environ["PACKAGES"]), os.environ["GITHUB_SHA"])
    else:
        sys.exit(__doc__)


if __name__ == "__main__":
    main()
