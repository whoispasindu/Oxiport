"""Write the license notices of the Rust crates compiled into a package.

Usage: python scripts/third_party_licenses.py <package> [--check]
"""

from __future__ import annotations

import argparse
import json
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
HEADER = "This package contains compiled code from the Rust crates below, each used under the license shown.\n"


def cargo(*args: str) -> str:
    command = ["cargo", *args, "--locked"]
    return subprocess.run(command, cwd=ROOT, check=True, capture_output=True, encoding="utf-8").stdout


def linked_crates(package: str) -> list[tuple[str, str]]:
    edges = ["-e", "normal,no-proc-macro", "--target", "all"]
    tree = cargo("tree", "-p", package, *edges, "--prefix", "none", "--no-dedupe", "-f", "{p}")
    crates = {tuple(line.split()[:2]) for line in tree.splitlines()}
    return sorted((name, version.lstrip("v")) for name, version in crates if name != package)


def license_text(folder: Path) -> str:
    for pattern in ("LICENSE-MIT*", "LICENSE*", "LICENCE*", "COPYING*"):
        for path in sorted(folder.glob(pattern)):
            text = path.read_text(encoding="utf-8")
            if "Permission is hereby granted, free of charge" in text:
                return "\n".join(line.rstrip() for line in text.strip().splitlines())
    sys.exit(f"{folder.name} has no MIT license file; add its notice by hand")


def notices(package: str) -> str:
    metadata = json.loads(cargo("metadata", "--format-version", "1"))
    folders = {(crate["name"], crate["version"]): Path(crate["manifest_path"]).parent for crate in metadata["packages"]}
    sections = [HEADER]
    for name, version in linked_crates(package):
        url = f"https://crates.io/crates/{name}/{version}"
        sections.append(f"{'=' * 80}\n{name} {version}\n{url}\n\n{license_text(folders[name, version])}\n")
    return "\n".join(sections)


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("package", help="folder name in packages/")
    parser.add_argument("--check", action="store_true", help="fail if the file is out of date")
    args = parser.parse_args()
    target = ROOT / "packages" / args.package / "THIRD-PARTY-LICENSES.txt"
    expected = notices(f"oxiport-{args.package}")
    if not args.check:
        target.write_text(expected, encoding="utf-8", newline="\n")
    elif not target.exists() or target.read_text(encoding="utf-8") != expected:
        sys.exit(f"{target.name} is out of date; run python scripts/third_party_licenses.py {args.package}")


if __name__ == "__main__":
    main()
