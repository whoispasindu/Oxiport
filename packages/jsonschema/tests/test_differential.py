"""Compares random schemas, data and changed classes with the original library."""

from __future__ import annotations

import copy
import math
import random
import warnings
from collections.abc import Callable
from decimal import Decimal
from typing import Any

import pytest
import referencing
from referencing import jsonschema as specifications

import oxiport_jsonschema

SPECIFICATIONS = {
    "Draft3Validator": specifications.DRAFT3,
    "Draft4Validator": specifications.DRAFT4,
    "Draft6Validator": specifications.DRAFT6,
    "Draft7Validator": specifications.DRAFT7,
    "Draft201909Validator": specifications.DRAFT201909,
    "Draft202012Validator": specifications.DRAFT202012,
}
DRAFTS = list(SPECIFICATIONS)
NAMES = ["a", "b", "c", "ab", "é", "x y", "1", "", "𝒳"]
TYPES = ["string", "number", "integer", "boolean", "null", "array", "object"]
PATTERNS = ["^a", "b$", "^[a-c]+$", ".", "^$", "\\d", "(a|b)", "é", "[^a]", "^.{1,2}$", "(?i)A", "a||b"]
FORMATS = ["email", "ipv4", "ipv6", "date", "regex", "uuid", "idn-email", "time", "unknown", "date-time"]
TEXTS = [
    "",
    "a",
    "b",
    "ab",
    "abc",
    "é",
    "𝒳",
    "a\ud800",
    "2024-02-29",
    "2023-02-29",
    "127.0.0.1",
    "::1",
    "a@b",
    "(",
    "a\n",
]
NUMBERS = [0, 1, 2, 3, -1, 1.0, 2.0, 0.5, 1.5, -0.0, 0.1, 0.3, 2**53, 2**53 + 1, float(2**53), 2**70, -(2**63), 1e308]
ODD = [math.nan, math.inf, 10**400, (1, 2), Decimal("1.5"), b"a", {1}, ..., object]
REFERENCES = [
    "#",
    "#/definitions/a",
    "#/definitions/b",
    "#/definitions/a/not",
    "#x",
    "inner",
    "other",
    "#/properties/a",
]
SCHEMAS = ["not", "contains", "propertyNames", "if", "then", "else", "items", "additionalProperties", "additionalItems"]
LISTS = ["allOf", "anyOf", "oneOf", "prefixItems", "items", "extends"]
OBJECTS = ["properties", "patternProperties", "dependentSchemas", "dependencies"]
SIZES = [f"{limit}{what}" for limit in ("min", "max") for what in ("Length", "Items", "Properties", "Contains")]
LIMITS = ["minimum", "maximum", "exclusiveMinimum", "exclusiveMaximum", "multipleOf", "divisibleBy"]


class Maker:
    """Makes random values and schemas."""

    def __init__(self, seed: int, draft: str, *, is_odd: bool) -> None:
        self.random = random.Random(seed)
        self.draft = DRAFTS.index(draft)
        self.is_odd = is_odd

    def value(self, depth: int = 3) -> Any:
        kind = self.random.random()
        if depth and kind > 0.75:
            return {self.random.choice(NAMES): self.value(depth - 1) for _ in range(self.random.randint(0, 4))}
        if depth and kind > 0.5:
            values = [self.value(depth - 1) for _ in range(self.random.randint(0, 3))]
            return values * 2 if self.random.random() < 0.2 else values
        if self.is_odd and kind < 0.05:
            return self.random.choice(ODD)
        return self.random.choice(self.random.choice([TEXTS, NUMBERS, [True, False, None]]))

    def schema(self, depth: int = 2) -> Any:
        if self.random.random() < 0.1:
            return self.random.choice([True, False]) if self.draft > 1 else {}
        schema = dict(self.keyword(depth) for _ in range(self.random.choice([1, 2, 2, 3, 5])))
        if self.random.random() < 0.12:
            schema["$ref"] = self.random.choice(REFERENCES)
        if self.random.random() < 0.05:
            schema["id" if self.draft < 2 else "$id"] = self.random.choice(["inner", "#x", "http://localhost/z"])
        return schema

    def root(self) -> Any:
        schema = self.schema()
        if isinstance(schema, dict):
            schema["definitions"] = {"a": self.schema(1), "b": self.schema(1)}
        return schema

    def keyword(self, depth: int) -> tuple[str, Any]:
        choose = self.random.choice
        makers: list[Callable[[], tuple[str, Any]]] = [
            lambda: ("type", choose([choose(TYPES), self.random.sample(TYPES, 2)])),
            lambda: ("enum", [self.value(1) for _ in range(3)]),
            lambda: (choose(SIZES), choose([0, 1, 2, 3, 2.0])),
            lambda: (choose(LIMITS), choose([1, 2, 3, 0.5, 0.1, 1.5, 2**53])),
            lambda: (choose(["const", "default"]), self.value(1)),
            lambda: ("uniqueItems", choose([True, False])),
            lambda: ("pattern", choose(PATTERNS)),
            lambda: ("format", choose(FORMATS)),
            lambda: ("required", True if self.draft == 0 else self.names()),
            lambda: ("dependentRequired", {choose(NAMES): self.names() for _ in range(2)}),
            lambda: (choose(["additionalProperties", "unevaluatedProperties", "unevaluatedItems"]), False),
        ]
        if depth:
            makers += 2 * [
                lambda: (choose(SCHEMAS), self.schema(depth - 1)),
                lambda: (choose(LISTS), [self.schema(depth - 1) for _ in range(self.random.randint(1, 3))]),
                lambda: (choose(OBJECTS), self.schemas(depth)),
                lambda: ("properties", self.schemas(depth)),
            ]
        return choose(makers)()

    def names(self) -> list[str]:
        return [self.random.choice(NAMES) for _ in range(self.random.randint(0, 3))]

    def schemas(self, depth: int) -> dict[str, Any]:
        return {
            self.random.choice([*NAMES, "^a", "."]): self.schema(depth - 1) for _ in range(self.random.randint(0, 3))
        }


def describe(error: Any) -> Any:
    """Everything that a program can see of an error."""
    cause = error.cause and (type(error.cause).__name__, str(error.cause))
    paths = [list(error.path), list(error.schema_path), list(error.absolute_path)]
    values = [repr(each) for each in (error.validator, error.validator_value, error.instance, error.schema)]
    return type(error).__name__, error.message, paths, values, cause, [describe(each) for each in error.context]


def outcome(function: Callable[[], Any]) -> Any:
    """The result or the error of a function."""
    try:
        return function()
    except RecursionError:
        return "RecursionError"
    except Exception as error:
        if hasattr(error, "schema_path"):
            return describe(error)
        return type(error).__name__, str(error).replace("oxiport_", "")


def results(module: Any, cls: Any, schema: Any, instance: Any, options: dict[str, Any]) -> list[Any]:
    schema, instance = copy.deepcopy((schema, instance))
    return [
        outcome(lambda: cls.check_schema(schema)),
        outcome(lambda: cls(schema, **options).is_valid(instance)),
        outcome(lambda: [describe(error) for error in cls(schema, **options).iter_errors(instance)]),
        outcome(lambda: cls(schema, **options).validate(instance)),
        outcome(lambda: module.validate(instance, schema, cls=cls, **options)),
        outcome(lambda: describe(module.exceptions.best_match(cls(schema, **options).iter_errors(instance)))),
        outcome(lambda: repr(instance)),
    ]


def compare(
    original: Any, seed: int, change: Callable[[Any, str], tuple[Any, dict[str, Any]]], *, is_odd: bool
) -> None:
    draft = DRAFTS[seed % len(DRAFTS)]
    maker = Maker(seed, draft, is_odd=is_odd)
    schema = maker.root()
    changed = [(module, *change(module, draft)) for module in (original, oxiport_jsonschema)]
    for _ in range(3):
        instance = maker.value()
        expected, found = (results(module, cls, schema, instance, options) for module, cls, options in changed)
        assert found == expected, (seed, draft, schema)


@pytest.fixture(autouse=True)
def _quiet():
    with warnings.catch_warnings():
        warnings.simplefilter("ignore")
        yield


def unchanged(module: Any, draft: str) -> tuple[Any, dict[str, Any]]:
    return getattr(module, draft), {}


def with_formats(module: Any, draft: str) -> tuple[Any, dict[str, Any]]:
    return getattr(module, draft), {"format_checker": module.FormatChecker()}


def with_registry(module: Any, draft: str) -> tuple[Any, dict[str, Any]]:
    specification = SPECIFICATIONS[draft]
    resource = specification.create_resource({"type": "string", "definitions": {"a": {"minimum": 2}}})
    return getattr(module, draft), {"registry": referencing.Registry().with_resource("other", resource)}


def with_keyword(module: Any, draft: str) -> tuple[Any, dict[str, Any]]:
    def default(validator, value, instance, schema):
        if isinstance(instance, str):
            yield module.ValidationError("no text")

    return module.validators.extend(getattr(module, draft), {"default": default}), {}


def with_defaults(module: Any, draft: str) -> tuple[Any, dict[str, Any]]:
    """The recipe of the documentation that changes the data."""
    cls = getattr(module, draft)

    def properties(validator, value, instance, schema):
        for name, inner in value.items():
            if isinstance(inner, dict) and "default" in inner:
                instance.setdefault(name, inner["default"])
        yield from cls.VALIDATORS["properties"](validator, value, instance, schema)

    return module.validators.extend(cls, {"properties": properties}), {}


def with_types(module: Any, draft: str) -> tuple[Any, dict[str, Any]]:
    cls = getattr(module, draft)
    checker = cls.TYPE_CHECKER.redefine("array", lambda checker, value: isinstance(value, (list, tuple)))
    return module.validators.extend(cls, type_checker=checker.remove("null")), {}


def with_subclass(module: Any, draft: str) -> tuple[Any, dict[str, Any]]:
    return type("Mine", (getattr(module, draft),), {}), {}


CHANGES = [unchanged, with_formats, with_registry, with_keyword, with_defaults, with_types, with_subclass]


@pytest.mark.parametrize("change", CHANGES)
def test_random_schemas(original: Any, change: Callable[..., Any]):
    for seed in range(200 if change is unchanged else 60):
        compare(original, seed, change, is_odd=False)


def test_odd_values(original: Any):
    for seed in range(1000, 1200):
        compare(original, seed, unchanged, is_odd=True)


def test_data_that_changes_between_errors(original: Any):
    for seed in range(2000, 2300):
        draft = DRAFTS[seed % len(DRAFTS)]
        maker = Maker(seed, draft, is_odd=False)
        schema, instance = maker.root(), maker.value()
        found = [collect(getattr(module, draft), schema, instance, seed) for module in (original, oxiport_jsonschema)]
        assert found[0] == found[1], (seed, draft, schema)


def collect(cls: Any, schema: Any, instance: Any, seed: int) -> list[Any]:
    """Change the data after each error, while the validator still works on it."""
    schema, instance = copy.deepcopy((schema, instance))
    change, found = random.Random(seed), []

    def go() -> None:
        for error in cls(schema).iter_errors(instance):
            found.append(describe(error))
            target = change.choice([error.instance, error.schema, schema])
            if isinstance(target, dict):
                target[change.choice([*NAMES, "type", "enum"])] = change.choice([1, "a", {}, []])
            elif isinstance(target, list) and target:
                target.pop()
            if len(found) > 10:
                return

    return [outcome(go), found]
