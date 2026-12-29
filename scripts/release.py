"""Decide what the CI and Release workflows run, and record a finished release.

Usage:
    python scripts/release.py tests     write packages=<json list> and tests=<json map of each system to
                                        its jobs> to GITHUB_OUTPUT
    python scripts/release.py plan      write packages=<json list>, oldest=<json map of each package to its oldest
                                        Python> and publish=<true|false> to GITHUB_OUTPUT
    python scripts/release.py finish    tag each released package and record it on the website
"""

from __future__ import annotations

import json
import os
import re
import subprocess
import sys
from pathlib import Path

import tomllib

ROOT = Path(__file__).resolve().parent.parent
PACKAGES = ROOT / "packages"
TOOLS = ROOT / "site" / "data" / "tools.json"
RELEASES = ROOT / "site" / "data" / "releases"
RELEASE_FILES = {".github/workflows/release.yml", "scripts/release.py"}
RELEASE_SAMPLES = {"chardet", "exifread", "pygments", "xlrd"}
TEST_FILES = {
    ".github/workflows/ci.yml",
    ".github/workflows/test.yml",
    "scripts/release.py",
    "Cargo.toml",
    "rust-toolchain.toml",
}
LINUX = "ubuntu-24.04"
SYSTEMS = [LINUX, "macos-latest", "windows-latest"]
NEWEST_PYTHON = "3.15"
EXTRA_LINUX_PYTHON = {"3.9": "3.10", "3.11": "3.13"}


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


def oldest_python(package: str) -> str:
    project = tomllib.loads((PACKAGES / package / "pyproject.toml").read_text(encoding="utf-8"))["project"]
    match = re.fullmatch(r">=(3\.\d+)", project.get("requires-python", ""))
    if not match:
        sys.exit(f"{package}: requires-python must look like >=3.10")
    return match.group(1)


def changed_files(base: str) -> set[str]:
    return set(git("diff", "--name-only", "--no-renames", "-z", base, "HEAD").split("\0")) - {""}


def changed_packages(files: set[str]) -> set[str]:
    names = {path.split("/")[1] for path in files if path.startswith("packages/") and path.count("/") > 1}
    return {name for name in names if (PACKAGES / name / "pyproject.toml").is_file()}


def locked_crates(commit: str) -> dict[str, set[tuple[str, str, str]]]:
    crates = tomllib.loads(git("show", f"{commit}:Cargo.lock"))["package"]
    by_name = {key: crate for crate in crates for key in (crate["name"], f"{crate['name']} {crate['version']}")}
    result = {}
    for package in all_packages():
        found: set[tuple[str, str, str]] = set()
        waiting = [f"oxiport-{package}"]
        while waiting:
            crate = by_name.get(" ".join(waiting.pop().split()[:2]))
            if crate is None:
                continue
            key = (crate["name"], crate["version"], crate.get("checksum", ""))
            if key not in found:
                found.add(key)
                waiting += crate.get("dependencies", [])
        result[package] = found
    return result


def pytest_options(commit: str) -> dict[str, object]:
    return tomllib.loads(git("show", f"{commit}:pyproject.toml")).get("tool", {}).get("pytest", {})


def packages_to_test() -> list[str]:
    if os.environ["GITHUB_EVENT_NAME"] != "pull_request":
        return all_packages()
    base = git("merge-base", os.environ["BASE_SHA"], "HEAD").strip()
    files = changed_files(base)
    if TEST_FILES & files:
        return all_packages()
    if "pyproject.toml" in files and pytest_options(base) != pytest_options("HEAD"):
        return all_packages()
    packages = changed_packages(files)
    if "Cargo.lock" in files:
        before, after = locked_crates(base), locked_crates("HEAD")
        packages |= {package for package in all_packages() if before[package] != after[package]}
    return sorted(packages)


def test_matrix(packages: list[str]) -> dict[str, list[dict[str, str]]]:
    matrix = {system: [] for system in SYSTEMS}
    for package in packages:
        oldest = oldest_python(package)
        for system in SYSTEMS:
            extra = [EXTRA_LINUX_PYTHON[oldest]] if system == LINUX and oldest in EXTRA_LINUX_PYTHON else []
            for python in [oldest, *extra, NEWEST_PYTHON]:
                matrix[system].append({"package": package, "python": python})
    return matrix


def plan() -> tuple[list[str], bool]:
    event = os.environ["GITHUB_EVENT_NAME"]
    if event == "workflow_dispatch":
        return [os.environ["INPUT_PACKAGE"]], False
    if event == "pull_request":
        base = git("merge-base", os.environ["BASE_SHA"], "HEAD").strip()
        files = changed_files(base)
        return sorted(changed_packages(files) | (RELEASE_SAMPLES if RELEASE_FILES & files else set())), False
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


def date_releases() -> list[str]:
    tags = git("tag", "--list", "--format=%(refname:short) %(creatordate:short)")
    dates = dict(line.split() for line in tags.splitlines())
    dated = []
    for path in sorted(RELEASES.glob("*.json")):
        releases = json.loads(path.read_text(encoding="utf-8"))
        latest = releases[0]
        date = dates.get(f"{path.stem}-v{latest['version']}")
        if date and "date" not in latest:
            latest["date"] = date
            path.write_text(json.dumps(releases, indent=2, ensure_ascii=False) + "\n", encoding="utf-8", newline="\n")
            dated.append(path.stem)
    return dated


def finish(packages: list[str], commit: str) -> None:
    tags = set(git("tag", "--list").split())
    new_tags = [tag(package) for package in packages if tag(package) not in tags]
    for name in new_tags:
        git("tag", "-a", name, "-m", f"oxiport-{name.replace('-v', ' ', 1)}", commit)
    if new_tags:
        git("push", "origin", *new_tags)
    shown = sorted({package for package in packages if mark_published(package)} | set(date_releases()))
    if shown:
        git("commit", "-m", f"Show {', '.join(shown)} as published", "--", str(TOOLS), str(RELEASES))
        git("pull", "--rebase", "origin", "main")
        git("push", "origin", "HEAD:main")


def write_outputs(**outputs: str) -> None:
    with open(os.environ["GITHUB_OUTPUT"], "a", encoding="utf-8") as file:
        for name, value in outputs.items():
            file.write(f"{name}={value}\n")
            print(f"{name}={value}")


def main() -> None:
    command = sys.argv[1] if len(sys.argv) == 2 else ""
    if command == "tests":
        packages = packages_to_test()
        write_outputs(packages=json.dumps(packages), tests=json.dumps(test_matrix(packages)))
    elif command == "plan":
        packages, publish = plan()
        for package in packages:
            if not re.fullmatch(r"[a-z0-9_-]+", package) or package not in all_packages():
                sys.exit(f"unknown package {package!r}")
            version(package)
        oldest = {package: oldest_python(package) for package in packages}
        write_outputs(packages=json.dumps(packages), oldest=json.dumps(oldest), publish=str(publish).lower())
    elif command == "finish":
        finish(json.loads(os.environ["PACKAGES"]), os.environ["GITHUB_SHA"])
    else:
        sys.exit(__doc__)


if __name__ == "__main__":
    main()
