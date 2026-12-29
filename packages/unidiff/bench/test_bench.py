"""Benchmarks on patches with one small hunk through thousands of lines."""

from io import StringIO

import pytest

import oxiport_unidiff as port


@pytest.fixture(scope="session")
def original():
    return pytest.importorskip("unidiff")


def sample(size):
    files, lines = {"small": (1, 3), "medium": (3, 80), "large": (12, 600)}[size]
    return "".join(
        f"diff --git a/file{n} b/file{n}\n--- a/file{n}\n+++ b/file{n}\n"
        f"@@ -1,{lines} +1,{lines} @@ details\n" + "".join(f"-old {i}\n+new {i}\n" for i in range(lines))
        for n in range(files)
    )


def calls(module, text):
    parsed = module.PatchSet(text)
    hunk = parsed[0][0]
    lines = text.splitlines(keepends=True)
    return {
        "text": lambda: module.PatchSet(text),
        "bytes": lambda: module.PatchSet(text.encode()),
        "stream": lambda: module.PatchSet(StringIO(text)),
        "lines": lambda: module.PatchSet(lines),
        "metadata": lambda: module.PatchSet(text, metadata_only=True),
        "from_string": lambda: module.PatchSet.from_string(text),
        "count": lambda: (parsed.added, parsed.removed),
        "hunk_count": lambda: (hunk.added, hunk.removed),
        "side": lambda: (hunk.source, hunk.target),
        "valid": hunk.is_valid,
        "render": lambda: str(parsed),
    }


@pytest.mark.parametrize("which", ["original", "port"])
@pytest.mark.parametrize("size", ["small", "medium", "large"])
@pytest.mark.parametrize(
    "op",
    ["text", "bytes", "stream", "lines", "metadata", "from_string", "count", "hunk_count", "side", "valid", "render"],
)
def test_bench(benchmark, original, which, size, op):
    module = port if which == "port" else original
    benchmark(calls(module, sample(size))[op])
