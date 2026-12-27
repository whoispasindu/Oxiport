"""Tests of the port alone, without the original library installed."""

from __future__ import annotations

import collections
import copy
import importlib
import json
import math
import pickle
import threading
import time
from pathlib import Path
from typing import Any

import pytest
import tomllib
from jsonpointer import JsonPointer

import oxiport_jsonpatch as port
from oxiport_jsonpatch import _fast

PYPROJECT = Path(__file__).resolve().parents[1] / "pyproject.toml"
DEFAULT_OPTS = (True, False, False)


def nest(depth: int, leaf: Any) -> Any:
    """Wraps a leaf value in nested single-key dicts."""
    value = leaf
    for _ in range(depth):
        value = {"a": value}
    return value


def test_metadata_attributes() -> None:
    """Checks original and port version and metadata attributes."""
    data = tomllib.loads(PYPROJECT.read_text(encoding="utf-8"))
    assert port.__oxiport_version__ == data["project"]["version"]
    assert port.__version__ == "1.49"
    assert port.__license__ == "BSD-3-Clause"
    assert port.__author__ == "Stefan Kögl <stefan@skoegl.net>"
    assert port.__website__ == "https://github.com/stefankoegl/python-json-patch"


def test_rust_handles_ordinary_calls() -> None:
    """Checks that every method of _fast.library accepts ordinary inputs."""
    patch = port.JsonPatch([{"op": "add", "path": "/b", "value": 2}])
    assert _fast.library.check(patch) is True
    assert _fast.library.check(port.JsonPatchWithAppend([{"op": "append", "path": "/s", "value": "!"}])) is True
    assert _fast.library.diff({"a": 1}, {"a": 2}, json.dumps, JsonPointer, DEFAULT_OPTS) == [
        {"op": "replace", "path": "/a", "value": 2}
    ]
    assert _fast.library.diff({"s": "hi"}, {"s": "hi!"}, json.dumps, JsonPointer, (True, False, True)) == [
        {"op": "append", "path": "/s", "value": "!"}
    ]
    original = {"a": [1, {"b": True}]}
    copied = _fast.library.deepcopy(original)
    assert copied == original and copied is not original and copied["a"] is not original["a"]
    assert _fast.library.apply(patch, {"a": 1}) == ({"a": 1, "b": 2}, 1)
    assert _fast.library.keeps_loader() is True
    assert _fast.library.multidict([("a", 1), ("b", 2)]) == {"a": 1, "b": 2}
    assert _fast.library.multidict([("a", 1), ("a", 2)]) == {"a": [1, 2]}


@pytest.mark.parametrize(
    ("src", "dst"),
    [
        ({"a": (1, 2)}, {"a": (1, 3)}),
        (collections.OrderedDict(a=1), collections.OrderedDict(a=2)),
        ({"a": math.nan}, {"a": math.nan}),
        ({"a": 1}, {"a": math.nan}),
        ({"a": 2**63}, {"a": 2**63 + 1}),
        ({"a": -(2**63) - 1}, {"a": 0}),
        ({1: "a"}, {1: "b"}),
        ({"a": "\ud800"}, {"a": "b"}),
        ({"a": "b"}, {"a": "x" * 1000 + "\ud800"}),
        (nest(202, 1), nest(202, 2)),
    ],
)
def test_diff_declines_unusual_inputs(src: Any, dst: Any) -> None:
    """Checks that _fast.library.diff declines inputs outside plain JSON limits."""
    assert _fast.library.diff(src, dst, json.dumps, JsonPointer, DEFAULT_OPTS) is None


@pytest.mark.parametrize("value", [(1, 2), collections.OrderedDict(a=1), {1: "a"}, nest(202, 1)])
def test_deepcopy_declines_unusual_inputs(value: Any) -> None:
    """Checks that _fast.library.deepcopy declines non-plain and deeply nested values."""
    assert _fast.library.deepcopy(value) is None


def test_declines_custom_dumps_pointer_subclass_and_non_str_key() -> None:
    """Checks diff, check, and apply decline custom dumps, pointer subclasses, and non-str keys."""

    class OwnPointer(JsonPointer):
        pass

    assert _fast.library.diff({"a": 1}, {"a": 2}, lambda v: json.dumps(v), JsonPointer, DEFAULT_OPTS) is None
    assert _fast.library.diff({"a": 1}, {"a": 2}, json.dumps, OwnPointer, DEFAULT_OPTS) is None
    patch = port.JsonPatch([{"op": "add", "path": "/a", "value": 1}], pointer_cls=OwnPointer)
    assert _fast.library.check(patch) is None and _fast.library.apply(patch, {}) is None
    plain = port.JsonPatch([])
    plain.patch = [{1: 2, "op": "add", "path": "/a", "value": 1}]
    assert _fast.library.check(plain) is None and _fast.library.apply(plain, {}) is None


def test_apply_stops_on_failure_and_atomic_rolls_back() -> None:
    """Checks exception, op attribute, partial mutation, and atomic rollback."""
    ops = [
        {"op": "add", "path": "/a", "value": 1},
        {"op": "replace", "path": "/missing", "value": 2},
        {"op": "add", "path": "/b", "value": 3},
    ]
    patch = port.JsonPatch(ops)
    assert _fast.library.apply(patch, {}) == ({"a": 1}, 1)
    doc: dict[str, Any] = {}
    with pytest.raises(port.JsonPatchPathNotFound) as info:
        patch.apply(doc, in_place=True)
    assert isinstance(info.value.op, port.PatchOperation) and isinstance(info.value.op, port.ReplaceOperation)
    assert info.value.op.location == "/missing" and info.value.op.operation == ops[1] and doc == {"a": 1}
    atomic_doc: dict[str, Any] = {"x": 0}
    with pytest.raises(port.JsonPatchPathNotFound) as atomic_info:
        patch.apply(atomic_doc, in_place=True, atomic=True)
    assert isinstance(atomic_info.value.op, port.ReplaceOperation) and atomic_doc == {"x": 0}
    tuple_ops = [{"op": "add", "path": "/a", "value": 1}, {"op": "add", "path": "/b", "value": (2, 3)}]
    tuple_patch = port.JsonPatch(tuple_ops)
    assert _fast.library.apply(tuple_patch, {}) == ({"a": 1}, 1)
    assert tuple_patch.apply({}) == {"a": 1, "b": (2, 3)}


def test_shared_object_in_diff_and_isolation_from_docs() -> None:
    """Checks that repeated values share one copy inside the patch, separate from docs."""
    shared = {"x": [1, 2]}
    patch = port.make_patch({}, {"a": shared, "b": shared})
    assert patch.patch == [
        {"op": "add", "path": "/a", "value": {"x": [1, 2]}},
        {"op": "add", "path": "/b", "value": {"x": [1, 2]}},
    ]
    first, second = patch.patch[0]["value"], patch.patch[1]["value"]
    assert first is second and first is not shared and first["x"] is not shared["x"]
    shared["x"].append(99)
    assert first["x"] == [1, 2]
    patch.apply({})["a"]["x"].append(77)
    assert first["x"] == [1, 2]


def test_monkeypatch_add_operation_apply(monkeypatch: pytest.MonkeyPatch) -> None:
    """Checks that replacing AddOperation._apply is noticed and used."""
    called: list[str] = []

    def custom_apply(self: Any, obj: Any, journal: Any) -> Any:
        called.append(self.location)
        obj["hook"] = self.operation["value"]
        return obj

    monkeypatch.setattr(port.AddOperation, "_apply", custom_apply)
    patch = port.JsonPatch([{"op": "add", "path": "/a", "value": 1}])
    assert _fast.library.apply(patch, {}) is None and patch.apply({}) == {"hook": 1} and called == ["/a"]


def test_monkeypatch_diff_builder_and_json_equal(monkeypatch: pytest.MonkeyPatch) -> None:
    """Checks that replacing DiffBuilder._item_added and _json_equal is noticed."""
    called: list[Any] = []
    orig_added = port.DiffBuilder._item_added

    def custom_added(self: Any, path: Any, key: Any, item: Any) -> Any:
        called.append((path, key, item))
        return orig_added(self, path, key, item)

    monkeypatch.setattr(port.DiffBuilder, "_item_added", custom_added)
    assert _fast.library.diff({"a": 1}, {"a": 1, "b": 2}, json.dumps, JsonPointer, DEFAULT_OPTS) is None
    assert port.make_patch({"a": 1}, {"a": 1, "b": 2}).patch == [{"op": "add", "path": "/b", "value": 2}]
    assert called == [((), "b", 2)]

    monkeypatch.setattr(port, "_json_equal", lambda first, second: True)
    test_patch = port.JsonPatch([{"op": "test", "path": "/a", "value": 999}])
    assert _fast.library.apply(test_patch, {"a": 1}) is None and test_patch.apply({"a": 1}) == {"a": 1}


def test_subclass_with_own_operations_and_get_operation(monkeypatch: pytest.MonkeyPatch) -> None:
    """Checks custom operations on a subclass and monkeypatched JsonPatch._get_operation."""

    class SetZero(port.PatchOperation):
        def _apply(self, obj: Any, journal: Any) -> Any:
            obj[self.pointer.parts[0]] = 0
            return obj

    class OwnPatch(port.JsonPatch):
        operations = dict(port.JsonPatch.operations, zero=SetZero)

    own = OwnPatch([{"op": "zero", "path": "/a"}])
    assert _fast.library.check(own) is None and _fast.library.apply(own, {"a": 5}) is None
    assert own.apply({"a": 5}) == {"a": 0}

    seen: list[dict[str, Any]] = []
    orig_get = port.JsonPatch._get_operation
    monkeypatch.setattr(port.JsonPatch, "_get_operation", lambda self, op: (seen.append(op), orig_get(self, op))[1])
    patch = port.JsonPatch([{"op": "add", "path": "/a", "value": 1}])
    assert _fast.library.check(patch) is None and seen == [{"op": "add", "path": "/a", "value": 1}]


def test_subclass_methods_and_loader_patch(monkeypatch: pytest.MonkeyPatch) -> None:
    """Checks subclass overrides and monkeypatched json.loads."""

    class PrefixPointer(JsonPointer):
        @classmethod
        def from_parts(cls, parts: Any) -> JsonPointer:
            return JsonPointer("/p/" + "/".join(str(part) for part in parts))

    assert port.make_patch({"a": 1}, {"a": 2}, pointer_cls=PrefixPointer).patch == [
        {"op": "replace", "path": "/p/a", "value": 2}
    ]
    monkeypatch.setattr(port.json, "loads", lambda text, **kw: [])
    assert _fast.library.keeps_loader() is None
    monkeypatch.undo()
    assert _fast.library.keeps_loader() is True
    loaded = port.JsonPatch.from_string("[]", loads=lambda text: [{"op": "add", "path": "/x", "value": 7}])
    assert loaded.patch == [{"op": "add", "path": "/x", "value": 7}]


def check_clones(obj: Any) -> None:
    """Checks copy, deepcopy, and pickle round-trip equality and type."""
    for clone in (copy.copy(obj), copy.deepcopy(obj), pickle.loads(pickle.dumps(obj))):
        assert type(clone) is type(obj) and clone == obj


def test_copy_and_pickle() -> None:
    """Checks shallow copy, deep copy, and pickling of patches and operations."""
    ops = [
        {"op": "add", "path": "/a", "value": [1, 2]},
        {"op": "remove", "path": "/b"},
        {"op": "replace", "path": "/c", "value": "x"},
        {"op": "move", "from": "/d", "path": "/e"},
        {"op": "copy", "from": "/f", "path": "/g"},
        {"op": "test", "path": "/h", "value": True},
    ]
    extra = [*ops, {"op": "append", "path": "/s", "value": "!"}]
    check_clones(port.JsonPatch(ops))
    check_clones(port.JsonPatchWithAppend(extra))
    for op_dict in extra:
        check_clones(port.JsonPatchWithAppend.operations[op_dict["op"]](op_dict))


def test_threads() -> None:
    """Checks running diff and apply in 8 threads at the same time."""
    src = [{"id": i, "v": i} for i in range(100)]
    dst = [{"id": i, "v": i + 1} if i % 10 == 0 else {"id": i, "v": i} for i in range(100)]
    expected = port.make_patch(src, dst).patch
    results: list[Any] = [None] * 8
    errors: list[Exception] = []

    def work(slot: int) -> None:
        try:
            made = port.make_patch(src, dst)
            results[slot] = (made.patch, made.apply(src))
        except Exception as err:
            errors.append(err)

    threads = [threading.Thread(target=work, args=(index,)) for index in range(8)]
    for thread in threads:
        thread.start()
    for thread in threads:
        thread.join()
    assert errors == [] and results == [(expected, dst)] * 8


def test_deep_nesting_boundary() -> None:
    """Checks depth 199 runs in Rust and depth 205 still works in Python."""
    assert _fast.library.deepcopy(nest(199, 1)) == nest(199, 1)
    assert _fast.library.diff(nest(199, 1), nest(199, 2), json.dumps, JsonPointer, DEFAULT_OPTS) == [
        {"op": "replace", "path": "/a" * 199, "value": 2}
    ]
    deep_src, deep_dst = nest(205, 1), nest(205, 2)
    patch = port.make_patch(deep_src, deep_dst)
    assert patch.patch == [{"op": "replace", "path": "/a" * 205, "value": 2}]
    assert patch.apply(deep_src, in_place=True) == deep_dst


def test_long_input_time_limit() -> None:
    """Checks diffing and applying on a large list finish within a generous limit."""
    src = [{"id": i, "name": f"n{i}", "vals": [i, i + 1]} for i in range(2000)]
    dst = list(src)
    dst[100] = {"id": 100, "name": "changed", "vals": [100, 101]}
    dst.append(dst.pop(50))
    dst.pop(1500)
    dst.insert(10, {"id": 9999, "name": "new", "vals": []})
    start = time.perf_counter()
    applied = port.make_patch(src, dst).apply(src)
    elapsed = time.perf_counter() - start
    assert applied == dst and elapsed < 5.0


def test_imported_submodules_are_no_change() -> None:
    """Python adds a module of a package to the package, which must not stop the Rust code."""
    importlib.import_module("json.tool")
    importlib.import_module("oxiport_jsonpatch.cli")
    assert _fast.library.keeps_loader() is True
    assert _fast.library.apply(port.JsonPatch([]), {}) == ({}, 0)
