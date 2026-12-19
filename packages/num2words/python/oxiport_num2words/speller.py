"""Connects the Rust functions that write whole numbers to the original classes."""

from __future__ import annotations

from functools import wraps
from typing import TYPE_CHECKING, Any

from ._core import Speller

if TYPE_CHECKING:
    from collections.abc import Callable, Iterable

Variant = tuple[tuple, dict[str, Any], int]


PLAIN_TYPES = frozenset([bool, int, str, type(None)])


def _signature(positional: tuple, named: dict[str, Any]) -> tuple | None:
    """A key for arguments that tells 1 from True. None if they are not all of plain types."""
    values = (*positional, *named.values())
    types = tuple(map(type, values))
    return (*named, values, types) if PLAIN_TYPES.issuperset(types) else None


def use_rust(
    converter: type,
    language: str,
    methods: Iterable[str],
    *,
    helpers: Iterable[str] = (),
    variants: Iterable[Variant] = (),
    has_cards: bool = False,
    choose: Callable[[Any], int | None] | None = None,
    precision: int | None = None,
) -> None:
    """Let Rust answer calls of `methods` with a whole number. The original code answers all others.

    :param converter: class that has the methods
    :param language: name of the Rust function
    :param methods: names of methods that give the same words for a whole number
    :param helpers: names of other methods and class attributes that the original code uses for it
    :param variants: other arguments that Rust supports, as positional, named and variant number
    :param has_cards: whether the words come from the `cards` of the converter
    :param choose: gives the variant of a call without other arguments, or None to use the original code
    :param precision: value that the original leaves in the `precision` attribute
    """
    methods = tuple(methods)
    known = {_signature(positional, named): number for positional, named, number in variants}
    spell = None

    def connect(method: Callable[..., str]) -> Callable[..., str]:
        @wraps(method)
        def write(self: Any, *args: Any, **kwargs: Any) -> str:
            is_plain = len(args) == 1 and not kwargs
            if (is_plain or (args and known)) and type(self) is converter:
                variant = 0 if choose is None else choose(self)
                if variant is not None and not is_plain:
                    variant = known.get(_signature(args[1:], kwargs))
                words = None if variant is None else spell(self, args[0], variant)
                if words is not None:
                    if precision is not None:
                        self.__dict__["precision"] = precision
                    return words
            return method(self, *args, **kwargs)

        return write

    for name in methods:
        setattr(converter, name, connect(vars(converter)[name]))
    converter._joins_in_rust = False
    if not has_cards:
        converter.__setattr__ = object.__setattr__
        converter.__delattr__ = object.__delattr__
    spell = Speller(language, converter, [*methods, *helpers], has_cards)
