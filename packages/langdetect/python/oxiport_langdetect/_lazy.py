"""Attributes that are built only when a program reads them."""

from __future__ import annotations

import random
import sys

TYPE_CHECKING = False
if TYPE_CHECKING:
    from typing import Any


def _missing(name: str, owner: Any, instance: Any = None) -> AttributeError:
    """The error for an attribute that is not there."""
    if instance is None:
        text, found = f"type object {owner.__name__!r} has no attribute {name!r}", owner
    else:
        text, found = f"{type(instance).__name__!r} object has no attribute {name!r}", instance
    return AttributeError(text) if sys.version_info < (3, 10) else AttributeError(text, name=name, obj=found)


def _undeletable(name: str, instance: Any) -> AttributeError:
    return AttributeError(name) if sys.version_info < (3, 11) else _missing(name, None, instance)


class WordsState:
    """What a factory and its detectors share: the Rust model, or the dictionary once a program has asked for it."""

    def __init__(self, model: Any = None, table: Any = None, has_table: bool = False) -> None:
        self.model = model
        self.table = table
        self.has_table = has_table
        self.unshared: Any = None

    def read(self) -> Any:
        """The dictionary for the library's own reading, which leaves the model in use."""
        if self.has_table:
            return self.table
        if self.unshared is None and self.model is not None:
            self.unshared = self.build()
        return self.unshared or {}

    def build(self) -> Any:
        """The dictionary, without keeping it."""
        if self.has_table:
            return self.table
        if self.unshared is not None:
            return self.unshared
        return {} if self.model is None else self.model.table()

    def __deepcopy__(self, memo: dict[int, Any]) -> WordsState:
        if not self.has_table:
            return WordsState(self.model)
        import copy

        return WordsState(None, copy.deepcopy(self.table, memo), True)

    def __reduce__(self) -> tuple[Any, ...]:
        return WordsState, (None, self.build(), True)


class RandomState:
    """The `random.Random` of a detector, or what Rust left in it."""

    def __init__(self, value: Any = None, made: bool = False) -> None:
        self.value = value
        self.made = made
        self.saved: Any = None

    def build(self) -> Any:
        """The generator, without keeping it."""
        if self.made:
            return self.value
        value = random.Random()
        if self.saved is not None:
            value.setstate(self.saved.state())
        return value

    def __deepcopy__(self, memo: dict[int, Any]) -> RandomState:
        import copy

        state = RandomState(copy.deepcopy(self.value, memo), self.made)
        state.saved = self.saved
        return state

    def __reduce__(self) -> tuple[Any, ...]:
        return RandomState, (self.build(), True)


class Words:
    """The attribute `word_lang_prob_map`."""

    def __get__(self, instance: Any, owner: Any = None) -> Any:
        state = None if instance is None else instance.__dict__.get("_words")
        if state is None:
            raise _missing("word_lang_prob_map", owner, instance)
        if not state.has_table:
            state.table, state.has_table = state.build(), True
        return state.table

    def __set__(self, instance: Any, value: Any) -> None:
        instance.__dict__["_words"] = WordsState(None, value, True)

    def __delete__(self, instance: Any) -> None:
        if instance.__dict__.pop("_words", None) is None:
            raise _undeletable("word_lang_prob_map", instance)


class Randomness:
    """The attribute `random`."""

    def __get__(self, instance: Any, owner: Any = None) -> Any:
        state = None if instance is None else instance.__dict__.get("_random")
        if state is None:
            raise _missing("random", owner, instance)
        if not state.made:
            state.value, state.made = state.build(), True
        return state.value

    def __set__(self, instance: Any, value: Any) -> None:
        instance.__dict__["_random"] = RandomState(value, True)

    def __delete__(self, instance: Any) -> None:
        if instance.__dict__.pop("_random", None) is None:
            raise _undeletable("random", instance)


def has_our_words(cls: type) -> bool:
    """Whether `word_lang_prob_map` of this class is still ours."""
    for base in cls.__mro__:
        found = base.__dict__.get("word_lang_prob_map")
        if found is not None:
            return type(found) is Words
    return False


def share_words(factory: Any, detector: Any) -> None:
    """Give a detector the words of its factory."""
    state = getattr(factory, "__dict__", {}).get("_words")
    cls = type(detector)
    is_ours = has_our_words(type(factory)) and has_our_words(cls) and cls.__setattr__ is object.__setattr__
    if type(state) is WordsState and is_ours:
        detector.__dict__["_words"] = state
    else:
        detector.word_lang_prob_map = factory.word_lang_prob_map


def read_words(detector: Any) -> Any:
    """`detector.word_lang_prob_map`, for code that does not change it or hand it out."""
    state = detector.__dict__.get("_words")
    if state is None or not has_our_words(type(detector)):
        return detector.word_lang_prob_map
    return state.read()


def reset_words(factory: Any) -> None:
    """Give a factory an empty `word_lang_prob_map`."""
    if has_our_words(type(factory)):
        factory.__dict__["_words"] = WordsState()
    else:
        factory.word_lang_prob_map = {}
