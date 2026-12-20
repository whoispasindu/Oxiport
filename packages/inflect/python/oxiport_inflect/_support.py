"""Minimal runtime helpers for the vendored upstream module."""

from __future__ import annotations

import functools
from collections.abc import Callable, Iterable, Iterator
from typing import Any, TypeVar

T = TypeVar("T")


def typechecked(function: Callable[..., Any]) -> Callable[..., Any]:
    checked: Callable[..., Any] | None = None

    @functools.wraps(function)
    def wrapper(*args: Any, **kwargs: Any) -> Any:
        nonlocal checked
        if checked is None:
            import typeguard

            checked = typeguard.typechecked(function)
        return checked(*args, **kwargs)

    return wrapper


def pass_none(func: Callable[..., Any]) -> Callable[..., Any]:
    @functools.wraps(func)
    def wrapper(param: Any, *args: Any, **kwargs: Any) -> Any:
        return None if param is None else func(param, *args, **kwargs)

    return wrapper


def windowed_complete(iterable: Iterable[T], n: int) -> Iterator[tuple[tuple[T, ...], tuple[T, ...], tuple[T, ...]]]:
    seq = tuple(iterable)
    size = len(seq)
    if not 0 <= n <= size:
        raise ValueError("n must be >= 0 and <= len(seq)")
    for i in range(size - n + 1):
        yield seq[:i], seq[i : i + n], seq[i + n :]
