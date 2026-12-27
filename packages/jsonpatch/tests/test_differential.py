"""Compares the port with the original library on random documents and patches."""

from __future__ import annotations

import collections
import contextlib
import copy
import datetime
import json
import math
import random
from collections.abc import Callable
from types import ModuleType
from typing import Any

import pytest
from jsonpointer import JsonPointer

import oxiport_jsonpatch as port

KEYS = ["a", "b", "c", "a/b", "m~n", "", "0", "1", "-", "é", "名", "😀", "~1", "a b", "01"]
SCALARS = [
    None,
    True,
    False,
    0,
    1,
    2,
    -1,
    1.0,
    0.0,
    -0.0,
    0.5,
    1e16,
    10**16,
    1e300,
    2**53,
    2.0**53,
    2**63,
    10**30,
    "",
    "a",
    "x",
    "x1",
    "1",
    "true",
    "é",
    "😀",
    "line\n",
    "a" * 50,
]
ODD = [
    math.nan,
    math.inf,
    -math.inf,
    "\ud800",
    "\ud83d\ude00",
    10**400,
    (1, 2),
    datetime.date(2020, 1, 1),
    collections.OrderedDict(a=1),
    collections.UserDict(a=1),
    {1: 2},
    {None: 1},
    b"x",
    {1, 2},
]
BAD_PATHS = [
    "a",
    "/~",
    "/~2",
    "/a/~",
    "//",
    "/",
    "/-",
    "/01",
    "/1_0",
    "/+1",
    "/ 1",
    "/１",
    "/99999999999999999999999",
    "/\ud800",
    5,
    None,
    ["a"],
    JsonPointer("/a"),
    JsonPointer("/a/0"),
]


def make_value(rng: random.Random, depth: int, odd: bool) -> Any:
    """Builds a random JSON-like value."""
    kind = rng.random()
    if odd and kind < 0.04:
        return copy.deepcopy(rng.choice(ODD))
    if depth <= 0 or kind < 0.4:
        return rng.choice(SCALARS) if rng.random() < 0.8 else rng.randrange(-5, 30)
    size = rng.choice([0, 1, 2, 3, 4, 6, 9])
    if kind < 0.7:
        return {rng.choice(KEYS): make_value(rng, depth - 1, odd) for _ in range(size)}
    if kind < 0.8:
        few = [make_value(rng, depth - 1, odd) for _ in range(3)]
        return [copy.deepcopy(rng.choice(few)) for _ in range(size * rng.choice([1, 1, 4]))]
    made = [make_value(rng, depth - 1, odd) for _ in range(size)]
    if made and rng.random() < 0.1:
        made.append(made[0])
    return made


def change_value(rng: random.Random, doc: Any, odd: bool, depth: int = 0) -> Any:
    """Returns a randomly modified copy of a document."""
    if depth > 6 or rng.random() < 0.08:
        return make_value(rng, 2, odd)
    if type(doc) is dict:
        made = dict(doc)
        for key in list(made):
            roll = rng.random()
            if roll < 0.12:
                made[rng.choice(KEYS)] = made.pop(key)
            elif roll < 0.2:
                del made[key]
            elif roll < 0.5:
                made[key] = change_value(rng, made[key], odd, depth + 1)
        if rng.random() < 0.3:
            made[rng.choice(KEYS)] = make_value(rng, 2, odd)
        return made
    if type(doc) is list:
        made = list(doc)
        for _ in range(rng.choice([0, 1, 1, 2, 4])):
            roll, at = rng.random(), rng.randrange(len(made) + 1)
            if roll < 0.3:
                made.insert(at, make_value(rng, 2, odd))
            elif made and roll < 0.55:
                made.pop(at % len(made))
            elif made and roll < 0.75:
                made.insert(at, made.pop(rng.randrange(len(made))))
            elif made and roll < 0.9:
                made[at % len(made)] = change_value(rng, made[at % len(made)], odd, depth + 1)
            elif roll < 0.95:
                rng.shuffle(made)
        return made
    return doc + rng.choice(["x", "é", ""]) if type(doc) is str and rng.random() < 0.6 else rng.choice(SCALARS)


def collect_paths(doc: Any, prefix: str = "") -> list[str]:
    """Lists JSON Pointer paths inside a document."""
    found = [prefix]
    if type(doc) is dict:
        for key, item in doc.items():
            if type(key) is str:
                escaped = key.replace("~", "~0").replace("/", "~1")
                found.extend(collect_paths(item, f"{prefix}/{escaped}"))
    elif type(doc) is list:
        for index, item in enumerate(doc):
            found.extend(collect_paths(item, f"{prefix}/{index}"))
        found.extend([f"{prefix}/-", f"{prefix}/{len(doc)}"])
    return found


def make_path(rng: random.Random, doc: Any) -> Any:
    """Picks a valid, extended, or invalid JSON Pointer path."""
    roll = rng.random()
    if roll < 0.04:
        return rng.choice(BAD_PATHS)
    found = rng.choice(collect_paths(doc))
    if roll < 0.15:
        return f"{found}/{rng.choice(['a', 'b', '0', '1', '-', 'x', 'a~1b'])}"
    return found


def make_operations(rng: random.Random, doc: Any, odd: bool) -> list[Any]:
    """Builds a list of valid and invalid patch operations."""
    made: list[Any] = []
    for _ in range(rng.choice([0, 1, 1, 2, 3, 5, 8])):
        name = rng.choice(["add", "add", "remove", "replace", "move", "copy", "test"])
        op: Any = {"op": name, "path": make_path(rng, doc)}
        if name in ("add", "replace", "test"):
            op["value"] = make_value(rng, 2, odd)
            if name == "test" and rng.random() < 0.85:
                with contextlib.suppress(Exception):
                    resolved = JsonPointer(op["path"]).resolve(doc)
                    op["value"] = copy.deepcopy(resolved) if rng.random() < 0.5 else resolved
                if type(op["value"]) is int and rng.random() < 0.2:
                    caster = float if rng.random() < 0.5 else bool
                    op["value"] = caster(op["value"]) if abs(op["value"]) < 1e300 else 1
        if name in ("move", "copy"):
            op["from"] = make_path(rng, doc)
        roll = rng.random()
        if roll < 0.02:
            op.pop(rng.choice(list(op)))
        elif roll < 0.03:
            op["op"] = rng.choice(["append", "x", 1, None, b"add", ["add"]])
        elif roll < 0.05:
            op["extra"] = 1
        elif roll < 0.06:
            op = rng.choice(["x", 5, None, [1], collections.OrderedDict(op), list(op.items())])
        elif roll < 0.08 and type(op.get("path")) is str:
            op = dict(reversed(op.items()))
        made.append(op)
    return made


def show(value: Any, seen: dict[int, int] | None = None) -> str:
    """Formats a value with exact types, key order, and container identity."""
    seen = {} if seen is None else seen
    if isinstance(value, dict | list | collections.UserDict):
        if id(value) in seen:
            return f"<{seen[id(value)]}>"
        seen[id(value)] = len(seen)
        if isinstance(value, list):
            return "[" + ",".join(show(item, seen) for item in value) + "]"
        items = ",".join(f"{show(key, seen)}:{show(val, seen)}" for key, val in value.items())
        return f"{type(value).__name__}{{{items}}}"
    if isinstance(value, tuple):
        return "(" + ",".join(show(item, seen) for item in value) + ")"
    if isinstance(value, JsonPointer):
        return f"P{value.parts}"
    return f"{type(value).__name__}:{ascii(value)[:500]}"


def show_error(err: Exception) -> tuple[Any, ...]:
    """Formats an exception with type, message, op attribute, and chain."""
    op = getattr(err, "op", "none")
    if hasattr(op, "operation"):
        op = (type(op).__name__, show(op.operation), op.location)
    elif op != "none":
        op = show(op)
    chain = (type(err.__cause__).__name__, type(err.__context__).__name__)
    return (type(err).__name__, str(err).replace("oxiport_jsonpatch", "jsonpatch"), op, chain)


def run_one(work: Callable[..., Any], *state: Any) -> tuple[tuple[str, Any], str]:
    """Runs a call on a deep copy of state and returns the outcome and final state."""
    copied = copy.deepcopy(state)
    try:
        made = work(*copied)
    except Exception as err:
        outcome: tuple[str, Any] = ("error", show_error(err))
    else:
        outcome = ("ok", show(made))
    return outcome, show(list(copied))


def assert_same(original: ModuleType, name: str, seed: int, work: Callable[..., Any], *state: Any) -> None:
    """Asserts that the original and the port produce the same outcome and state."""
    first = run_one(lambda *s: work(original, *s), *state)
    second = run_one(lambda *s: work(port, *s), *state)
    assert first == second, (name, seed, ascii(state)[:1000], ascii(first)[:1000], ascii(second)[:1000])


def op_diff(lib: ModuleType, src: Any, dst: Any, options: dict[str, Any], append: bool) -> list[Any]:
    cls = lib.JsonPatchWithAppend if append else lib.JsonPatch
    patch = cls.from_diff(src, dst, **options)
    assert type(patch) is cls and patch.pointer_cls is JsonPointer
    assert set(vars(patch)) == {"patch", "pointer_cls"}
    return [patch.patch, src, dst]


def op_create(lib: ModuleType, ops: Any) -> list[Any]:
    patch = lib.JsonPatch(ops)
    return [patch.patch, ops, [a is b for a, b in zip(patch.patch, ops, strict=True)]]


def op_apply(lib: ModuleType, doc: Any, ops: Any, in_place: bool, atomic: bool, append: bool) -> list[Any]:
    if append:
        made = lib.JsonPatchWithAppend(ops).apply(doc, in_place, atomic)
    else:
        made = lib.apply_patch(doc, ops, in_place=in_place, atomic=atomic)
    return [made, made is doc, doc, ops]


def op_text(lib: ModuleType, body: str, doc: Any) -> list[Any]:
    patch = lib.JsonPatch.from_string(body)
    return [patch.patch, patch.to_string(), lib.apply_patch(doc, body)]


@pytest.mark.parametrize("seed", range(8))
def test_diff_random(original: ModuleType, seed: int) -> None:
    """Compares random diffs with and without optimization, tests, and append."""
    rng = random.Random(seed)
    for _ in range(40):
        odd = rng.random() < 0.25
        src = make_value(rng, rng.choice([1, 2, 3, 4, 5]), odd)
        dst = change_value(rng, src, odd) if rng.random() < 0.9 else make_value(rng, 3, odd)
        options: dict[str, Any] = {}
        if rng.random() < 0.25:
            options["optimization"] = False
        if rng.random() < 0.3:
            options["generate_test_ops"] = rng.choice([True, 1])
        assert_same(original, "diff", seed, op_diff, src, dst, options, rng.random() < 0.2)


@pytest.mark.parametrize("seed", range(4))
def test_diff_large_lists(original: ModuleType, seed: int) -> None:
    """Compares diffs of long lists with repeated and moved items."""
    rng = random.Random(seed + 100)
    for _ in range(6):
        limit, size = rng.choice([3, 50, 900]), rng.choice([240, 600])
        src = [rng.randrange(limit) for _ in range(size)]
        dst = [rng.randrange(limit) for _ in range(size)]
        if rng.random() < 0.7:
            dst = change_value(rng, change_value(rng, src, False), False)
        assert_same(original, "diff_list", seed, op_diff, src, dst, {}, False)


@pytest.mark.parametrize("seed", range(8))
def test_create_random(original: ModuleType, seed: int) -> None:
    """Compares JsonPatch creation on valid and malformed operation lists."""
    rng = random.Random(seed + 200)
    for _ in range(40):
        odd = rng.random() < 0.25
        ops = make_operations(rng, make_value(rng, rng.choice([1, 2, 3, 4]), odd), odd)
        assert_same(original, "create", seed, op_create, ops)


@pytest.mark.parametrize("seed", range(8))
def test_apply_random(original: ModuleType, seed: int) -> None:
    """Compares apply_patch and JsonPatchWithAppend.apply on random inputs."""
    rng = random.Random(seed + 300)
    for _ in range(40):
        odd = rng.random() < 0.25
        src = make_value(rng, rng.choice([1, 2, 3, 4]), odd)
        dst = change_value(rng, src, odd) if rng.random() < 0.9 else make_value(rng, 3, odd)
        ops = make_operations(rng, src, odd)
        if rng.random() < 0.3:
            with contextlib.suppress(Exception):
                ops = original.make_patch(src, dst).patch
        flags = (rng.random() < 0.4, rng.random() < 0.3, rng.random() < 0.2)
        assert_same(original, "apply", seed, op_apply, src, ops, *flags)


@pytest.mark.parametrize("seed", range(8))
def test_apply_text_random(original: ModuleType, seed: int) -> None:
    """Compares loading, dumping, and applying patches given as JSON text."""
    rng = random.Random(seed + 400)
    for _ in range(40):
        odd = rng.random() < 0.2
        src = make_value(rng, rng.choice([1, 2, 3]), odd)
        try:
            body = json.dumps(make_operations(rng, src, odd))
        except (TypeError, ValueError):
            continue
        if rng.random() < 0.2:
            body = body.replace('"path"', '"op": "x", "path"', 1) if rng.random() < 0.5 else body.replace("}", "", 1)
        assert_same(original, "text", seed, op_text, body, src)


@pytest.mark.parametrize("seed", range(4))
def test_odd_values(original: ModuleType, seed: int) -> None:
    """Compares diff, create, and apply on documents rich in unusual values."""
    rng = random.Random(seed + 500)
    for _ in range(25):
        src = make_value(rng, 3, True)
        dst, ops = change_value(rng, src, True), make_operations(rng, src, True)
        assert_same(original, "odd_diff", seed, op_diff, src, dst, {"generate_test_ops": rng.random() < 0.5}, False)
        assert_same(original, "odd_create", seed, op_create, ops)
        assert_same(original, "odd_apply", seed, op_apply, src, ops, True, rng.random() < 0.5, False)
    assert_same(original, "dup_text", seed, op_text, '[{"op":"add","path":"/a","value":1,"value":2}]', {})
