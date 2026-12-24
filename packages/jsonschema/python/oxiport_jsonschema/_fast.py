"""Asks the Rust code which data is valid. The original code does everything that it does not know."""

from __future__ import annotations

import sys
from types import ModuleType
from typing import Any

try:
    from oxiport_jsonschema import _core

    if not _core.is_home():
        raise ImportError("subinterpreter")
except ImportError as error:
    if "subinterpreter" not in str(error):
        raise
    _core = None

VERSION = "4.26.0"
VALID, SCHEMA_IS_VALID, UNKNOWN = 2, 1, 0


def _version() -> str:
    if _core is not None:
        return _core.__version__
    from importlib.metadata import version

    return version("oxiport-jsonschema")


OXIPORT_VERSION = _version()
_library = None if _core is None else _core.Library()


class NoRules:
    """Knows nothing, so that the original code does everything."""

    def attach(self, cls: type) -> None:
        """Take the class that `create` has made."""

    def is_valid(self, validator: Any, instance: Any) -> bool | None:
        """Whether the instance is valid, or nothing if that is not known."""
        return None

    def skip(self, validator: Any, instance: Any, start: int) -> int:
        """The next one of the validator's keywords that the original code has to look at, or -1 if there is none."""
        return start

    def skip_below(self, validator: Any, instance: Any, schema: Any, resolver: Any) -> int:
        """The first keyword of a schema inside that the original code has to look at, or -1 if there is none."""
        return 0

    def skip_rest(self, validator: Any, instance: Any, schema: Any, start: int) -> int:
        """The next keyword of a schema inside that the original code has to look at."""
        return start

    def is_valid_schema(self, cls: type, schema: Any, format_checker: Any) -> bool:
        """Whether it is known that there is nothing wrong with the schema."""
        return False


def rules_for(applicable_validators: Any, specification: Any) -> Any:
    """What the Rust code has to know about a class that `create` makes."""
    return NoRules() if _library is None else _library.rules(applicable_validators, specification)


def validate(cls: Any, instance: Any, schema: Any, args: tuple[Any, ...], kwargs: dict[str, Any]) -> int:
    """What is known before `jsonschema.validate` makes a validator."""
    if _library is None or args or not kwargs.keys() <= {"format_checker"} or type(cls) is not type:
        return UNKNOWN
    return _library.validate(cls, instance, schema, kwargs.get("format_checker"))


def _has_known_references() -> bool:
    from oxiport_jsonschema._probe import agrees

    return agrees(_library.resolve)


def start(*modules: ModuleType) -> None:
    """Remember the library the way it is now. The Rust code works only as long as it stays like that."""
    if _library is not None:
        parts = {module.__name__.rpartition(".")[2]: module for module in modules}
        parts["validators"] = sys.modules["oxiport_jsonschema.validators"]
        _library.fill(parts, _has_known_references)
