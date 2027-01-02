"""Fetch the sample files that a package's original tests read and this repository leaves out.

Usage:
    python scripts/samples.py <package>

A package without such files needs nothing, so the workflows run this for every package.
"""

from __future__ import annotations

import shutil
import subprocess
import sys
import tempfile
from pathlib import Path
from typing import NamedTuple

PACKAGES = Path(__file__).resolve().parent.parent / "packages"


class Samples(NamedTuple):
    repository: str
    commit: str
    folder: str
    target: str


SAMPLES = {
    "pdfminer-six": Samples(
        "pdfminer/pdfminer.six", "9e1243c4ad000bf9bbe60e81fc8dde2fccc0ed3b", "samples", "tests/samples"
    ),
    "xlrd": Samples(
        "python-excel/xlrd", "3a19d22014d7b3f3041b7188d21a653c18c709bf", "tests/samples", "tests/upstream/samples"
    ),
    "striprtf": Samples(
        "joshy/striprtf", "3bf7d94328f54381b68ca38fe8a296e496d27232", "tests", "tests/upstream/samples/tests"
    ),
}


def fetch(samples: Samples, target: Path) -> None:
    with tempfile.TemporaryDirectory() as folder:

        def git(*args: str) -> None:
            subprocess.run(["git", "-C", folder, "-c", "core.autocrlf=false", *args], check=True)

        git("init", "--quiet")
        git("fetch", "--quiet", "--depth=1", f"https://github.com/{samples.repository}", samples.commit)
        git("checkout", "--quiet", samples.commit, "--", samples.folder)
        shutil.copytree(Path(folder) / samples.folder, target)


def main() -> None:
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    samples = SAMPLES.get(sys.argv[1])
    if samples is None:
        return
    target = PACKAGES / sys.argv[1] / samples.target
    if target.exists():
        print(f"{target} is already there")
        return
    fetch(samples, target)


if __name__ == "__main__":
    main()
