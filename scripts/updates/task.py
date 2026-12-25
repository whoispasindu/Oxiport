"""Write what somebody needs to update a package: both source releases, their differences and a TASK.md."""

from __future__ import annotations

import hashlib
import io
import re
import shutil
import subprocess
import sys
import tarfile
from pathlib import Path, PurePosixPath

from originals import ROOT, Update, download, pypi

OUTPUT = ROOT / "target" / "updates"
MOST_FILES = 40
SHARED_FILES = ["README.md", "site/data/tools.json"]
AGENT_FILES = {".cursorrules", "AGENTS.md", "CLAUDE.md", "GEMINI.md"}
LAST_FOLDERS = {"doc", "docs", "test", "tests"}


def is_needed(path: PurePosixPath) -> bool:
    """Leave out hidden folders and instructions for AI agents, which an agent could take for its own."""
    return path.name not in AGENT_FILES and not any(folder.startswith(".") for folder in path.parts[:-1])


def unpack_source(name: str, version: str, folder: Path) -> None:
    """Unpack a source release without its top folder, after checking its hash."""
    source = next((file for file in pypi(name, version)["urls"] if file["filename"].endswith(".tar.gz")), None)
    if source is None:
        sys.exit(f"{name} {version} has no .tar.gz source release on PyPI")
    content = download(source["url"])
    if hashlib.sha256(content).hexdigest() != source["digests"]["sha256"]:
        sys.exit(f"{source['filename']} does not have the hash that PyPI gives")

    def without_top_folder(member: tarfile.TarInfo, path: str) -> tarfile.TarInfo | None:
        inner = member.name.partition("/")[2]
        wanted = inner and is_needed(PurePosixPath(inner))
        return tarfile.data_filter(member.replace(name=inner), path) if wanted else None

    with tarfile.open(fileobj=io.BytesIO(content)) as archive:
        archive.extractall(folder, filter=without_top_folder)


def git(*args: str, cwd: Path = ROOT) -> str:
    command = ["git", "-c", "core.quotepath=off", "-c", "core.autocrlf=false", *args]
    result = subprocess.run(command, cwd=cwd, capture_output=True, encoding="utf-8", errors="replace")
    if result.returncode > 1:
        sys.exit(result.stderr)
    return result.stdout


def difference(folder: Path, *options: str) -> str:
    return git("diff", "--no-index", "--no-renames", *options, "old", "new", cwd=folder)


def describe(added: str, removed: str, old: str, new: str) -> str:
    if new == "/dev/null":
        return f"`{old.partition('/')[2]}` removed"
    size = "binary" if added == "-" else f"+{added} -{removed}"
    return f"`{new.partition('/')[2]}` {'new, ' if old == '/dev/null' else ''}{size}"


def changed_files(folder: Path) -> list[str]:
    """Describe the files that differ: code first, then tests and documents, each with the largest changes first."""
    fields = iter(difference(folder, "--numstat", "-z").split("\0"))
    files = []
    for counts, old, new in zip(fields, fields, fields):
        added, removed, _ = counts.split("\t")
        path = PurePosixPath(old if new == "/dev/null" else new)
        size = 0 if added == "-" else int(added) + int(removed)
        files.append((not LAST_FOLDERS.isdisjoint(path.parts), -size, describe(added, removed, old, new)))
    return [text for _, _, text in sorted(files)]


def version_lines(update: Update) -> list[str]:
    """List the lines of a package and of the shared files that have the old version, without the original's tests."""
    version = re.compile(rf"(?<![\w.]){re.escape(update.old)}(?!\.?\w)")
    folder = f"packages/{update.package}"
    found = []
    for path in git("ls-files", folder, *SHARED_FILES, f":!{folder}/tests/upstream").splitlines():
        lines = (ROOT / path).read_text(encoding="utf-8", errors="ignore").splitlines()
        found += [f"`{path}:{number}`" for number, line in enumerate(lines, 1) if version.search(line)]
    return found


def bullets(lines: list[str]) -> str:
    more = [f"and {len(lines) - MOST_FILES} more"] if len(lines) > MOST_FILES else []
    return "\n".join(f"- {line}" for line in lines[:MOST_FILES] + more)


def task(update: Update, files: list[str]) -> str:
    note = f" ({update.note})" if update.note else ""
    python = f", was {update.old_python}" if update.old_python != update.new_python else ""
    return f"""# Update oxiport-{update.package} to {update.original} {update.new}

Follow `UPDATING.md` in the repository. The package matches {update.original} {update.old} now.

- Released: {update.released:%Y-%m-%d}{note}
- Changelog: {update.changelog}
- Python: {update.new_python}{python}
- Package: `packages/{update.package}/`
- Sources, next to this file: `old/` is {update.old}, `new/` is {update.new}, and `changes.diff` has all changes.

## Changed files

{bullets(files)}

## Lines that name the old version

{bullets(version_lines(update))}
"""


def prepare(update: Update) -> str:
    """Write the folder of an update, and return the path of its TASK.md."""
    folder = OUTPUT / update.package
    if folder.exists():
        shutil.rmtree(folder)
    unpack_source(update.original, update.old, folder / "old")
    unpack_source(update.original, update.new, folder / "new")
    (folder / "changes.diff").write_text(difference(folder), encoding="utf-8", newline="\n")
    path = folder / "TASK.md"
    path.write_text(task(update, changed_files(folder)), encoding="utf-8", newline="\n")
    return path.relative_to(ROOT).as_posix()
