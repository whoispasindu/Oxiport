"""Benchmarks of the port against the original on the same inputs."""

from __future__ import annotations

import json
import random
import subprocess
import sys
from collections.abc import Callable
from typing import Any

import pytest

import oxiport_jsonpatch

original = pytest.importorskip("jsonpatch")

SMALL_SRC = {"a": 1, "b": "hello", "c": [1, 2, 3]}
SMALL_DST = {"a": 2, "b": "hello", "c": [1, 2, 4], "d": True}
SMALL_PATCH = [{"op": "replace", "path": "/a", "value": 2}]

MEDIUM_SRC = {f"section_{s}": {f"key_{k}": s * 10 + k for k in range(10)} for s in range(6)}
MEDIUM_DST = {section: dict(values) for section, values in MEDIUM_SRC.items()}
MEDIUM_DST["section_0"]["key_0"] = 999
MEDIUM_DST["section_2"]["added"] = True
del MEDIUM_DST["section_4"]["key_9"]
MEDIUM_DST["section_5"]["key_3"] = "updated"
MEDIUM_PATCH = [{"op": "replace", "path": f"/section_{i % 6}/key_{i % 10}", "value": i + 100} for i in range(20)]
MEDIUM_PATCH_TEXT = json.dumps(MEDIUM_PATCH)

LIST_300_SRC = [{"id": i, "name": f"item-{i}", "active": i % 2 == 0, "score": i * 10} for i in range(300)]
LIST_300_DST = [dict(item) for item in LIST_300_SRC]
for idx in range(0, 100, 10):
    LIST_300_DST[idx]["score"] += 1
for idx in range(290, 200, -10):
    LIST_300_DST.pop(idx)
for idx in range(5):
    LIST_300_DST.insert(idx * 20, LIST_300_DST.pop(-1 - idx))
LIST_300_PATCH = oxiport_jsonpatch.make_patch(LIST_300_SRC, LIST_300_DST).patch

NUMS_A = list(range(200))
NUMS_B = list(NUMS_A)
random.Random(42).shuffle(NUMS_B)

OPS_100 = [{"op": "add", "path": f"/k{i}", "value": i} for i in range(100)]

TUPLE_SRC = {"items": [(i, i + 1) for i in range(30)], "label": "a"}
TUPLE_DST = {"items": [(i, i + 2) if i % 5 == 0 else (i, i + 1) for i in range(30)], "label": "b"}


@pytest.fixture(params=["original", "port"])
def module(request: pytest.FixtureRequest) -> Any:
    """Returns either the original jsonpatch module or the port."""
    if request.param == "port":
        return oxiport_jsonpatch
    return original


def often(work: Callable[..., Any], *arguments: Any, times: int = 200) -> Callable[[], None]:
    """Calls short work many times to reduce clock noise."""

    def repeat() -> None:
        for _ in range(times):
            work(*arguments)

    return repeat


def test_make_patch_small(benchmark: Any, module: Any) -> None:
    """Diffs two small dicts."""
    benchmark(often(module.make_patch, SMALL_SRC, SMALL_DST))


def test_make_patch_config(benchmark: Any, module: Any) -> None:
    """Diffs a nested config with 60 keys and 4 changes."""
    benchmark(module.make_patch, MEDIUM_SRC, MEDIUM_DST)


def test_make_patch_lists_300_dicts(benchmark: Any, module: Any) -> None:
    """Diffs lists of 300 dicts with changes, moves, and removals."""
    benchmark(module.make_patch, LIST_300_SRC, LIST_300_DST)


def test_make_patch_shuffled_numbers(benchmark: Any, module: Any) -> None:
    """Diffs two shuffled lists of 200 numbers."""
    benchmark(module.make_patch, NUMS_A, NUMS_B)


def test_make_patch_equal(benchmark: Any, module: Any) -> None:
    """Diffs two equal documents."""
    benchmark(module.make_patch, MEDIUM_SRC, MEDIUM_SRC)


def test_apply_small(benchmark: Any, module: Any) -> None:
    """Applies one operation to a small document."""
    benchmark(often(module.apply_patch, SMALL_SRC, SMALL_PATCH))


def test_apply_medium(benchmark: Any, module: Any) -> None:
    """Applies 20 operations to a medium config document."""
    benchmark(module.apply_patch, MEDIUM_SRC, MEDIUM_PATCH)


def test_apply_lists_300_dicts(benchmark: Any, module: Any) -> None:
    """Applies the diff patch of two lists of 300 dicts."""
    benchmark(module.apply_patch, LIST_300_SRC, LIST_300_PATCH)


def test_apply_in_place(benchmark: Any, module: Any) -> None:
    """Applies 20 idempotent replace operations in place."""
    target = {section: dict(values) for section, values in MEDIUM_SRC.items()}
    benchmark(module.apply_patch, target, MEDIUM_PATCH, True)


def test_apply_json_text(benchmark: Any, module: Any) -> None:
    """Applies a patch given as a JSON text."""
    benchmark(module.apply_patch, MEDIUM_SRC, MEDIUM_PATCH_TEXT)


def test_create_100_ops(benchmark: Any, module: Any) -> None:
    """Builds a JsonPatch from 100 operations."""
    benchmark(module.JsonPatch, OPS_100)


def test_make_patch_tuple(benchmark: Any, module: Any) -> None:
    """Diffs documents with tuples, which Rust declines."""
    benchmark(module.make_patch, TUPLE_SRC, TUPLE_DST)


def test_import(benchmark: Any, module: Any) -> None:
    """Starts Python and applies one patch in a subprocess."""
    code = (
        f"import {module.__name__} as library; "
        "library.apply_patch({'a': 1}, [{'op': 'add', 'path': '/b', 'value': 2}])"
    )
    benchmark.pedantic(subprocess.run, ([sys.executable, "-c", code],), {"check": True}, rounds=10)
