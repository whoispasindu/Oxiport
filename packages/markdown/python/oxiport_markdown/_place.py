"""A place on each `Markdown` object for what is known about it.

It goes away together with the object. `vars`, `copy` and `pickle` do not find it.
"""

from __future__ import annotations

TYPE_CHECKING = False
if TYPE_CHECKING:
    from typing import Any

NAME = "_oxiport_setup"
_PLACES: list[Any] = []


class _Names(tuple):
    """What `copyreg` reads instead of the name of the place: a name that no object has."""

    __slots__ = ()

    def __bool__(self) -> bool:
        return False


def hide(cls: type) -> None:
    """Take the place out of the class that has it in its `__slots__`, so that only this module can use it."""
    _PLACES.append(vars(cls)[NAME])
    delattr(cls, NAME)
    cls.__slots__ = _Names((f"{NAME}_hidden",))


def get(md: Any) -> Any:
    """What is known about an object, or nothing."""
    try:
        return _PLACES[0].__get__(md)
    except AttributeError:
        return None


def put(md: Any, value: Any) -> None:
    """Remember what is known about an object."""
    _PLACES[0].__set__(md, value)
