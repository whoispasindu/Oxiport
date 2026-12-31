"""Check native results, Python state, and fallback behavior."""

import subprocess
import sys
from collections import defaultdict
from decimal import Decimal

import pytest

from oxiport_genson import SchemaBuilder, SchemaGenerationError, SchemaNode, __oxiport_version__, __version__, _fast
from oxiport_genson.schema.strategies import Enum, Number, Object, String, Typeless


def test_versions_and_cli():
    assert __version__ == "1.4.0"
    assert __oxiport_version__ == "0.1.0"
    result = subprocess.run(
        [sys.executable, "-m", "oxiport_genson", "--help"], check=True, capture_output=True, text=True
    )
    assert result.stdout.startswith("usage: genson ")


def test_native_batch_and_state():
    builder = SchemaBuilder(schema_uri=False)
    root = builder._root_node
    first_key = b"count".decode()
    other_key = b"count".decode()
    assert first_key is not other_key
    rows = [{first_key: 1, "label": "x"}, {"flag": True, other_key: 2.5}]
    assert _fast.library.add_object(root, rows) is True
    (array,) = root._active_strategies
    (item,) = array._items._active_strategies
    assert type(item) is Object
    assert list(vars(item)) == [
        "node_class",
        "_extra_keywords",
        "_properties",
        "_pattern_properties",
        "_required",
        "_include_empty_required",
    ]
    assert type(item._properties) is defaultdict
    assert item._properties.default_factory is builder.NODE_CLASS
    assert next(iter(item._properties)) is first_key
    assert next(iter(item._required)) is other_key
    assert list(item._properties) == ["count", "label", "flag"]
    required = item._required
    assert _fast.library.add_object(root, [{"extra": []}, {}]) is True
    assert item._required is required
    assert required == set()
    assert _fast.library.to_schema(root) == {
        "type": "array",
        "items": {
            "type": "object",
            "properties": {
                "count": {"type": "number"},
                "label": {"type": "string"},
                "flag": {"type": "boolean"},
                "extra": {"type": "array"},
            },
        },
    }


def test_union_order_and_empty_values():
    class Builder(SchemaBuilder):
        pass

    node = Builder()._root_node
    assert _fast.library.to_schema(node) == {}
    assert _fast.library.add_object(node, [5, None, True, {}, [], "", {"x": 1}, 2.5]) is True
    (outer,) = node._active_strategies
    assert [type(strategy).__name__ for strategy in outer._items._active_strategies] == [
        "Number",
        "Null",
        "Boolean",
        "Object",
        "List",
        "String",
    ]
    assert _fast.library.to_schema(node) == {
        "type": "array",
        "items": {
            "anyOf": [
                {"type": ["array", "boolean", "null", "number", "string"]},
                {"type": "object", "properties": {"x": {"type": "integer"}}},
            ],
        },
    }


def test_seeded_schema_containers_and_order():
    node = SchemaNode()
    example = [{"value": 1}]
    node.add_schema(
        {
            "type": "object",
            "examples": example,
            "properties": {"value": {"type": "array", "items": [{"type": "integer"}, {"type": "string"}]}},
            "patternProperties": {r"^x": {"type": "boolean"}},
            "required": [],
        }
    )
    expected = {
        "examples": [{"value": 1}],
        "type": "object",
        "properties": {"value": {"type": "array", "items": [{"type": "integer"}, {"type": "string"}]}},
        "patternProperties": {r"^x": {"type": "boolean"}},
        "required": [],
    }
    first = _fast.library.to_schema(node)
    second = _fast.library.to_schema(node)
    assert first == second == expected
    assert list(first) == ["examples", "type", "properties", "patternProperties", "required"]
    assert first["examples"] is second["examples"] is example
    assert first["properties"] is not second["properties"]
    assert first["properties"]["value"]["items"] is not second["properties"]["value"]["items"]
    assert first["required"] is not second["required"]
    assert _fast.library.add_object(node, {"xyz": 1}) is None
    assert _fast.library.to_schema(node) == expected


def test_required_is_sorted_by_code_point():
    node = SchemaNode()
    assert _fast.library.add_object(node, {"\U00010000": 1, "\uffff": 2, "a": 3}) is True
    assert _fast.library.to_schema(node)["required"] == ["a", "\uffff", "\U00010000"]


class Text(str):
    pass


@pytest.mark.parametrize("unusual", [(), Decimal("1"), Text("a"), "\ud800", 1 << 100, {1: "value"}])
def test_decline_is_atomic(unusual):
    node = SchemaNode().add_object([{"a": 1}])
    before = node.to_schema()
    assert _fast.library.add_object(node, [{"a": 2.5, "new": True}, unusual]) is None
    assert (
        node.to_schema()
        == before
        == {"type": "array", "items": {"type": "object", "properties": {"a": {"type": "integer"}}, "required": ["a"]}}
    )


def test_original_error_keeps_partial_state():
    node = SchemaNode()
    with pytest.raises(SchemaGenerationError, match=r"Could not find matching schema type for object: \(\)") as failure:
        node.add_object([{"ok": True}, {"done": 1, "bad": ()}])
    assert failure.value.__context__ is None
    assert node.to_schema() == {
        "type": "array",
        "items": {
            "type": "object",
            "properties": {"ok": {"type": "boolean"}, "done": {"type": "integer"}, "bad": {}},
            "required": ["ok"],
        },
    }


def test_modified_classes_and_unusual_strategies(monkeypatch):
    node = SchemaNode()
    monkeypatch.setattr(Number, "add_object", lambda self, obj: None)
    assert _fast.library.add_object(node, 1.5) is None
    assert node.add_object(1.5).to_schema() == {"type": "integer"}
    monkeypatch.setattr(String, "to_schema", lambda self: {"type": "changed"})
    node.add_object("a")
    assert _fast.library.to_schema(node) is None
    assert node.to_schema() == {"type": ["changed", "integer"]}


def test_enum_and_unhashable_type_decline():
    node = SchemaNode().add_schema({"enum": [1, 2]})
    assert type(node._active_strategies[0]) is Enum
    assert _fast.library.add_object(node, 3) is None
    assert _fast.library.to_schema(node) is None
    assert node.add_object(3).to_schema() == {"enum": [1, 2, 3]}
    strategy = Typeless(SchemaNode)
    strategy._extra_keywords["type"] = []
    node._active_strategies[:] = [strategy]
    assert _fast.library.to_schema(node) is None
    with pytest.raises(TypeError, match="unhashable type"):
        node.to_schema()
    strategy._extra_keywords["title"] = "manual"
    assert _fast.library.to_schema(node) is None
    assert node.to_schema() == {"type": [], "title": "manual"}


def test_type_only_result_uses_the_canonical_type_key():
    node = SchemaNode().add_object(0)
    (strategy,) = node._active_strategies
    key = b"type".decode()
    type_key = sys.intern(b"type".decode())
    assert key is not type_key
    strategy._extra_keywords[key] = "seed"
    schema = _fast.library.to_schema(node)
    assert schema == {"type": "integer"}
    assert next(iter(schema)) is type_key


def test_shared_property_node_declines():
    node = SchemaNode().add_object({"a": 0, "b": 0})
    (strategy,) = node._active_strategies
    strategy._properties["b"] = strategy._properties["a"]
    assert _fast.library.add_object(node, {"a": "", "b": True}) is None
    base = {"type": "object", "properties": {"a": {"type": "integer"}, "b": {"type": "integer"}}}
    assert node.to_schema() == {**base, "required": ["a", "b"]}
    assert node.add_object({"a": "", "b": True}).to_schema() == {
        "type": "object",
        "properties": {
            "a": {"type": ["boolean", "integer", "string"]},
            "b": {"type": ["boolean", "integer", "string"]},
        },
        "required": ["a", "b"],
    }


def test_cycles_and_custom_node():
    class Custom(SchemaNode):
        def __len__(self):
            return 10

    cycle = []
    cycle.append(cycle)
    assert _fast.library.add_object(SchemaNode(), cycle) is None
    assert _fast.library.add_object(Custom(), 1) is None
    assert _fast.library.to_schema(Custom()) is None
