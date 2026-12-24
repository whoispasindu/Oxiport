"""Behaviour of the port in cases that the upstream tests do not cover."""

from __future__ import annotations

import contextlib
import gc
import importlib
import math
import pathlib
import pickle
import re
import signal
import sys
import time
import warnings
import weakref
from typing import Any

import pytest
import referencing
from referencing.jsonschema import DRAFT202012

import oxiport_jsonschema as port
from oxiport_jsonschema import _fast, _probe

DRAFTS = [
    port.Draft3Validator,
    port.Draft4Validator,
    port.Draft6Validator,
    port.Draft7Validator,
    port.Draft201909Validator,
    port.Draft202012Validator,
]
PERSON = {
    "type": "object",
    "properties": {
        "name": {"type": "string", "minLength": 1, "pattern": "^[A-Z]"},
        "age": {"type": "integer", "minimum": 0},
        "tags": {"type": "array", "items": {"$ref": "#/$defs/tag"}, "uniqueItems": True},
    },
    "required": ["name"],
    "additionalProperties": False,
    "$defs": {"tag": {"enum": ["a", "b", 1]}},
}
VALID = {"name": "Ann", "age": 3, "tags": ["a", 1]}


def rules(cls: Any) -> Any:
    """The object with which a class asks the Rust code."""
    cells = [cell.cell_contents for cell in cls.iter_errors.__closure__]
    return next(each for each in cells if type(each).__name__ == "Rules")


def knows(cls: Any, schema: Any, instance: Any, **options: Any) -> bool | None:
    return rules(cls).is_valid(cls(schema, **options), instance)


@pytest.mark.parametrize("cls", DRAFTS)
def test_rust_knows_the_usual(cls: Any):
    schema = {**PERSON, "required": True} if cls is port.Draft3Validator else PERSON
    assert knows(cls, {**schema, "required": []} if cls is not port.Draft3Validator else schema, VALID) is True
    assert knows(cls, schema, {**VALID, "tags": ["a", True]}) is False
    assert rules(cls).is_valid_schema(cls, schema, cls.FORMAT_CHECKER) is True


@pytest.mark.parametrize("cls", DRAFTS)
def test_meta_schemas_are_valid(cls: Any):
    assert rules(cls).is_valid_schema(cls, cls.META_SCHEMA, cls.FORMAT_CHECKER) is True


def test_references_are_as_in_the_installed_version():
    assert _probe.agrees(_fast._library.resolve)


def test_probe_finds_differences():
    def resolve(resolver, reference):
        found = _fast._library.resolve(resolver, reference)
        return found and (found[0], found[1] + "x", found[2])

    assert not _probe.agrees(resolve)


def test_numbers():
    cls = port.Draft202012Validator
    assert not cls({"const": 1}).is_valid(True)
    assert not cls({"enum": [[0]]}).is_valid([False])
    assert cls({"const": 1}).is_valid(1.0)
    assert cls({"type": "integer"}).is_valid(1.0)
    assert not port.Draft3Validator({"type": "integer"}).is_valid(1.0)
    assert cls({"multipleOf": 0.1}).is_valid(0.3) is False
    assert cls({"maximum": 2**53}).is_valid(2**53 + 1) is False
    assert cls({"maximum": float(2**53)}).is_valid(2**53 + 1) is False
    assert cls({"minimum": 1}).is_valid(math.nan)


def test_unique_numbers_with_the_same_hash():
    """The original sorts numbers, so many of them with one hash take no longer than others."""
    validator = port.Draft202012Validator({"uniqueItems": True})
    numbers = [number * sys.hash_info.modulus for number in range(20_000)]
    start = time.perf_counter()
    assert validator.is_valid(numbers)
    assert not validator.is_valid([*numbers, numbers[7]])
    assert time.perf_counter() - start < 2


def test_errors_of_wrong_schemas():
    with pytest.raises(port.exceptions.UnknownType):
        port.Draft202012Validator({"type": "nope"}).is_valid(1)
    with pytest.raises(re.error):
        port.Draft202012Validator({"pattern": "("}).is_valid("a")
    with pytest.raises(ZeroDivisionError):
        port.Draft202012Validator({"multipleOf": 0}).is_valid(1)
    with pytest.raises(RecursionError):
        port.Draft202012Validator({"$ref": "#"}).is_valid(1)


def test_a_schema_that_wants_another_draft():
    """`$ref` hides other keywords if the class of the outer schema says so."""
    inner = {"maxLength": 1, "$ref": "#/definitions/a", "$schema": "https://json-schema.org/draft/2019-09/schema"}
    schema = {"allOf": [inner], "definitions": {"a": {"type": "string"}}}
    assert port.Draft7Validator(schema).is_valid("long")
    assert not port.Draft201909Validator(schema).is_valid("long")


def test_errors_come_one_after_the_other():
    data = [1, "a", 2, "b"]
    errors = port.Draft202012Validator({"items": {"type": "integer"}}).iter_errors(data)
    assert next(errors).instance == "a"
    data[3] = 3
    assert next(errors, None) is None


def test_errors_when_the_schema_is_replaced():
    validator = port.Draft202012Validator({"type": "string", "properties": {"a": {}}, "additionalProperties": False})
    errors = validator.iter_errors({"b": 1})
    assert next(errors).validator == "type"
    validator.schema = {"properties": {"b": {}}}
    assert [error.validator for error in errors] == ["additionalProperties"]


@pytest.mark.parametrize(
    "schema",
    [{"properties": {"a": {}}}, {"required": ["a"]}, {"enum": [{"a": 1}]}, {"const": {"a": 1}}, {"minProperties": 1}],
)
def test_names_with_their_own_comparison(schema: Any):
    class Name(str):
        __hash__ = str.__hash__

        def __eq__(self, other: object) -> bool:
            return str.__eq__(self, other)

    assert knows(port.Draft202012Validator, schema, {Name("a"): 1}) is None
    assert port.Draft202012Validator(schema).is_valid({Name("a"): 1})


def test_changed_best_match(monkeypatch: pytest.MonkeyPatch):
    called = []
    monkeypatch.setattr(port.exceptions, "best_match", lambda errors: called.append(list(errors)))
    port.validate(1, {"type": "integer"})
    assert called == [[]]


@pytest.mark.parametrize("pattern", ["(?#[)[[a]", "(?x)#[\n[[a]"])
def test_warnings_come_from_the_keywords(pattern: str):
    re.purge()
    with warnings.catch_warnings(record=True) as seen:
        warnings.simplefilter("always")
        port.Draft202012Validator({"pattern": pattern}).is_valid("a")
    assert [pathlib.Path(each.filename).name for each in seen] == ["_keywords.py"]


def test_specification_of_a_program_is_asked_each_time():
    called = []
    own = referencing.Specification(
        name="own",
        id_of=called.append,
        subresources_of=lambda contents: [],
        anchors_in=lambda specification, contents: [],
        maybe_in_subresource=lambda segments, resolver, subresource: resolver,
    )
    inner = DRAFT202012.create_resource({"$defs": {"a": {"$id": "urn:inner", "type": "integer"}}})
    registry = referencing.Registry().with_resources([("urn:own", own.create_resource({})), ("urn:outer", inner)])
    validator = port.Draft202012Validator({"items": {"$ref": "urn:inner"}}, registry=registry)
    assert not validator.is_valid([1, "a"])
    assert len(called) == 2


@pytest.mark.skipif(sys.platform == "win32", reason="Windows has no timer signals")
def test_ctrl_c_in_a_long_comparison():
    def stop(*arguments: Any) -> None:
        raise KeyboardInterrupt

    numbers = [None, *(number * sys.hash_info.modulus for number in range(1, 6000))]
    before = signal.signal(signal.SIGALRM, stop)
    signal.setitimer(signal.ITIMER_REAL, 0.1)
    start = time.perf_counter()
    try:
        with pytest.raises(KeyboardInterrupt):
            port.Draft202012Validator({"uniqueItems": True}).is_valid(numbers)
    finally:
        signal.setitimer(signal.ITIMER_REAL, 0)
        signal.signal(signal.SIGALRM, before)
    assert time.perf_counter() - start < 2


def test_changed_class():
    cls = port.validators.extend(port.Draft7Validator)
    validator = cls({"type": "string"})
    assert not validator.is_valid(1)
    cls.VALIDATORS["type"] = lambda validator, value, instance, schema: None
    assert cls({"type": "string"}).is_valid(1)
    assert not validator.is_valid(1)


def test_changed_method(monkeypatch: pytest.MonkeyPatch):
    cls = port.Draft202012Validator
    monkeypatch.setattr(cls, "is_type", lambda self, instance, name: True)
    assert cls({"items": {"type": "string"}}).is_valid([1])
    monkeypatch.undo()
    assert not cls({"items": {"type": "string"}}).is_valid([1])


@pytest.mark.parametrize(
    ("module", "name", "schema", "instance"),
    [
        ("_keywords", "equal", {"const": 1}, 1),
        ("_utils", "equal", {"uniqueItems": True}, [1, 2]),
        ("_keywords", "find_additional_properties", {"additionalProperties": False}, {"a": 1}),
        ("_keywords", "len", {"maxLength": 1}, "a"),
        ("_types", "is_string", {"type": "string"}, "a"),
    ],
)
def test_changed_library(monkeypatch: pytest.MonkeyPatch, module: str, name: str, schema: Any, instance: Any):
    called = []

    def other(*arguments: Any) -> Any:
        called.append(arguments)
        return []

    changed = importlib.import_module(f"oxiport_jsonschema.{module}")
    monkeypatch.setattr(changed, name, other, raising=False)
    with contextlib.suppress(TypeError):
        port.Draft202012Validator(schema).is_valid(instance)
    assert called or name == "is_string"


def test_changed_meta_schema(monkeypatch: pytest.MonkeyPatch):
    port.Draft7Validator.check_schema({"title": "a"})
    monkeypatch.setitem(port.Draft7Validator.META_SCHEMA, "maxProperties", 0)
    with pytest.raises(port.SchemaError):
        port.Draft7Validator.check_schema({"title": "a"})


def test_format_functions_run():
    checker = port.FormatChecker()
    seen = []
    checker.checks("mine")(lambda value: seen.append(value) or value != "b")
    validator = port.Draft202012Validator({"items": {"format": "mine"}}, format_checker=checker)
    assert not validator.is_valid(["a", "b", "c"])
    assert seen == ["a", "b"]


def test_no_traces_in_objects():
    validator = port.Draft202012Validator(PERSON)
    before = dir(validator)
    validator.is_valid(VALID)
    assert dir(validator) == before


@pytest.mark.usefixtures("original")
def test_names_like_the_original(original: Any):
    ignored = {"_fast", "_core", "_probe", "__oxiport_version__", "__warningregistry__", "tests", "benchmarks", "cli"}
    for name in ("", ".validators", ".exceptions", "._keywords", "._utils", "._types", "._format", ".protocols"):
        mine = set(dir(importlib.import_module(f"oxiport_jsonschema{name}"))) - ignored
        assert mine == set(dir(sys.modules[f"jsonschema{name}"])) - ignored, name
    for name in ("Draft7Validator", "Draft202012Validator", "FormatChecker", "ValidationError"):
        assert dir(getattr(port, name)) == dir(getattr(original, name))


def test_errors_can_be_pickled():
    error = port.ValidationError("no", instance=1, path=["a"])
    copy = pickle.loads(pickle.dumps(error))
    assert (type(copy), copy.message, list(copy.path)) == (port.ValidationError, "no", ["a"])


def test_classes_can_be_freed():
    cls = port.validators.extend(port.Draft7Validator, {"title": lambda *arguments: None})
    assert cls({"items": {"title": "a", "type": "string"}}).is_valid(["a"])
    cls.check_schema({"title": "a"})
    reference = weakref.ref(cls)
    del cls
    gc.collect()
    assert reference() is None


def test_deprecated_ways_still_work():
    with warnings.catch_warnings():
        warnings.simplefilter("ignore", DeprecationWarning)
        resolver = port.RefResolver("", {}, store={"a": {"type": "string"}})
        assert not port.Draft7Validator({"$ref": "a"}, resolver=resolver).is_valid(1)
        assert not port.Draft7Validator({}).is_valid(1, {"type": "string"})
