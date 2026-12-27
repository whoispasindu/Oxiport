"""Compare complete object graphs and exceptions with unidiff."""

from __future__ import annotations

import difflib
import random
from io import StringIO
from pathlib import Path

import pytest

import oxiport_unidiff as port
from oxiport_unidiff import patch

SAMPLES = Path(__file__).parent / "upstream" / "samples"
PREFIX = "--- old\n+++ new\n"
KINDS = (
    "LINE_TYPE_CONTEXT",
    "LINE_TYPE_ADDED",
    "LINE_TYPE_REMOVED",
    "LINE_TYPE_EMPTY",
    "LINE_TYPE_NO_NEWLINE",
)


def shape(value, names, identities):
    """Record values, Python types, attribute order and aliasing in the graph."""
    kind = type(value).__name__
    if kind in ("PatchSet", "PatchedFile", "PatchInfo", "Hunk", "Line"):
        key = identities.setdefault(id(value), len(identities))
        fields = tuple((f, shape(v, names, identities)) for f, v in vars(value).items())
        children = tuple(shape(v, names, identities) for v in value) if isinstance(value, list) else ()
        shared = tuple(n for n in KINDS if getattr(value, "line_type", None) is getattr(names, n))
        return kind, key, fields, children, shared
    if isinstance(value, str):
        key = identities.setdefault(id(value), len(identities)) if len(value) > 1 else None
        return kind, value, key
    if type(value) is int and not -5 <= value <= 256:
        return kind, value, identities.setdefault(id(value), len(identities))
    return kind, value


def errors(exc):
    if exc is None:
        return None
    return type(exc).__name__, str(exc), errors(exc.__cause__), errors(exc.__context__), exc.__suppress_context__


def outcome(library, work):
    names = patch if library is port else library.patch
    try:
        result = work(library)
    except Exception as exc:
        return errors(exc)
    graph = shape(result, names, {})
    views = [
        (
            f.path,
            f.is_symlink,
            f.is_submodule,
            f.is_rename,
            f.added,
            f.removed,
            [(h.added, h.removed, h.source, h.target, h.is_valid(), str(h)) for h in f],
        )
        for f in result
    ]
    return graph, repr(result), str(result), result.added, result.removed, views


@pytest.mark.parametrize("sample", sorted(SAMPLES.glob("*.diff")), ids=lambda p: p.name)
@pytest.mark.parametrize("metadata", [False, True])
def test_samples(sample, metadata, original):
    data = sample.read_bytes()
    for make in (lambda: data, lambda: StringIO(data.decode("utf-8")), lambda: data.splitlines(keepends=True)):

        def work(library, make=make):
            value = make()
            encoding = "utf-8" if isinstance(value, list) else None
            return library.PatchSet(value, encoding=encoding, metadata_only=metadata)

        assert outcome(port, work) == outcome(original, work)


def unified(rng):
    words = ["", "α", "€", "😀", "a\t", "a\r", " U+0000\x00"]
    a = [rng.choice(words) + "\n" for _ in range(rng.randrange(8))]
    b = [rng.choice(words) + "\n" for _ in range(rng.randrange(8))]
    return "".join(difflib.unified_diff(a, b, "a/old file", "b/new file", "source", "target"))


@pytest.mark.parametrize("seed", [2, 73, 203])
def test_random_text(seed, original):
    rng = random.Random(seed)
    for _ in range(60):
        text = unified(rng)
        if rng.randrange(2):
            cut = rng.randrange(len(text) + 1)
            text = text[:cut] + rng.choice(["", "x", "\n", "\r", "\x00", "\ud800"]) + text[cut:]
        metadata = bool(rng.randrange(2))

        def work(library, text=text, metadata=metadata):
            return library.PatchSet(text, metadata_only=metadata)

        assert outcome(port, work) == outcome(original, work)


@pytest.mark.parametrize("newline", [None, "", "\n", "\r", "\r\n"])
def test_file_newlines(newline, tmp_path, original):
    path = tmp_path / "sample.diff"
    path.write_bytes((PREFIX + "@@ -1 +1 @@\r\n α\rα\r\n").encode())

    def work(library):
        return library.PatchSet.from_filename(path, encoding="utf-8", newline=newline)

    assert outcome(port, work) == outcome(original, work)


@pytest.mark.parametrize(
    "data",
    [
        None,
        42,
        [None],
        [b"x"],
        ["\udfff"],
        ["--- a\n", "+++ b\n", "@@ -١ +١ @@\n", " ok\n"],
        ["--- a\n", "+++ b\n", "@@ -0,0 +0,0 @@\n", "\\other\n"],
        ["new file mode 123\n"],
        [b"\xff"],
    ],
)
def test_rare_inputs(data, original):
    assert outcome(port, lambda lib: lib.PatchSet(data)) == outcome(original, lambda lib: lib.PatchSet(data))
