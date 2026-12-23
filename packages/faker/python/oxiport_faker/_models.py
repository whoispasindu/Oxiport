"""The shapes of provider methods that Rust knows, in the order of `MODELS` in `shapes.rs`. They are never called."""

from __future__ import annotations

from types import MethodType

TYPE_CHECKING = False
if TYPE_CHECKING:
    from typing import Any


def _element(self: Any) -> Any:
    return self.random_element(self.SOURCE)


def _numerified(self: Any) -> Any:
    return self.numerify(self.random_element(self.SOURCE))


def _bothified(self: Any) -> Any:
    return self.bothify(self.random_element(self.SOURCE))


def _parsed(self: Any) -> Any:
    return self.generator.parse(self.random_element(self.SOURCE))


def _parsed_pattern(self: Any) -> Any:
    pattern = self.random_element(self.SOURCE)
    return self.generator.parse(pattern)


def _numerified_parsed(self: Any) -> Any:
    return self.numerify(self.generator.parse(self.random_element(self.SOURCE)))


def _numerified_parsed_pattern(self: Any) -> Any:
    pattern = self.random_element(self.SOURCE)
    return self.numerify(self.generator.parse(pattern))


def _optional(self: Any) -> Any:
    if hasattr(self, "SOURCE"):
        return self.random_element(self.SOURCE)
    return self.OTHER()


MODELS = (
    _element,
    _numerified,
    _bothified,
    _parsed,
    _parsed_pattern,
    _numerified_parsed,
    _numerified_parsed_pattern,
    _optional,
)
METHOD = MethodType
