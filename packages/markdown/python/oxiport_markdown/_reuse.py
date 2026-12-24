"""Keeps what was found out about a `Markdown` object for others that are made with the same options."""

from __future__ import annotations

import logging
import sys

from . import _place, _reader, _setup, util
from ._guard import AllGuard

TYPE_CHECKING = False
if TYPE_CHECKING:
    from typing import Any

    from .core import Markdown

_LOGGER = logging.getLogger("MARKDOWN")
_NAMES = {name: value.partition(":")[0] for name, value in util.BUILT_IN_EXTENSIONS}
_NAMES.update({f"markdown.extensions.{module}": module for module in _NAMES.values()})
_OPTIONS = frozenset(("extensions", "extension_configs", "output_format", "tab_length"))
_SIMPLE = frozenset((str, int, bool, float, type(None)))
_MOST = 50
_SPARE = 4


class Template:
    """What all objects with the same options have in common, and some objects that can be used again."""

    def __init__(self, md: Markdown, guard: AllGuard) -> None:
        self.guard = guard
        self.setup = _setup.Setup(md)
        self.items = _setup.all_items(md)
        self.kinds = list(map(type, self.items))
        self.prefix = None if self.setup.notes is None else self.setup.notes.unique_prefix
        self.spare: list[Markdown] = []


_TEMPLATES: dict[Any, Any] = {}
_MISSING = object()


def _freeze(value: Any) -> Any:
    """A key for a simple value. Raises an error for others."""
    cls = type(value)
    if cls in _SIMPLE:
        return cls, value
    if cls is list or cls is tuple:
        return cls, tuple([_freeze(each) for each in value])
    if cls is dict:
        return cls, tuple([(_freeze(key), _freeze(each)) for key, each in value.items()])
    raise TypeError


def _key(options: dict[str, Any]) -> Any:
    """A key for the options of an object, or nothing if they are not simple."""
    if not options:
        return ()
    extensions = options.get("extensions", [])
    if not options.keys() <= _OPTIONS or type(extensions) not in (list, tuple):
        return None
    try:
        return _freeze(options) if all(name in _NAMES for name in extensions) else None
    except (RecursionError, TypeError):
        return None


def _modules(options: dict[str, Any]) -> list[str]:
    used = {_NAMES[name] for name in options.get("extensions", ())}
    if "extra" in used:
        extra = sys.modules[f"{__package__}.extensions.extra"]
        used.update(_NAMES[name] for name in extra.extensions)
    return [*_reader.BASE, f"{__package__}.core", f"{__package__}.extensions"] + [
        f"{__package__}.extensions.{name}" for name in used
    ]


def _template(options: dict[str, Any]) -> Template | None:
    """What is known for some options, if nobody has changed the classes. The second object makes it."""
    key = _key(options)
    if key is None or _setup._core is None:
        return None
    template = _TEMPLATES.get(key, _MISSING)
    if template is _MISSING:
        if len(_TEMPLATES) >= _MOST:
            _TEMPLATES.clear()
        _TEMPLATES[key] = None
        return None
    if template is not None:
        return template if template.guard.is_unchanged() else None
    if _LOGGER.isEnabledFor(logging.DEBUG):
        return None
    try:
        guard = AllGuard(_modules(options))
        if not guard.is_unchanged():
            return None
        template = Template(_reader.make_hidden(options), guard)
    except (_reader.Unknown, AttributeError, KeyError, TypeError, UnicodeError, ValueError):
        return None
    _TEMPLATES[key] = template
    return template


def prepare(md: Markdown, options: dict[str, Any]) -> None:
    """Use what is known about the options of a new object."""
    template = _template(options)
    if template is not None:
        setup = template.setup.bind(md, template.items, template.kinds)
        if setup is not None:
            _place.put(md, setup)


def take(options: dict[str, Any]) -> tuple[Template | None, Markdown | None]:
    """An object that was made with some options and is not in use any more."""
    if _LOGGER.isEnabledFor(logging.DEBUG):
        return None, None
    template = _template(options)
    try:
        return template, template.spare.pop() if template is not None else None
    except IndexError:
        return template, None


def give_back(template: Template | None, md: Markdown) -> None:
    """Keep an object for the next one who needs it, if it is as good as new."""
    if template is not None and len(template.spare) < _SPARE and _setup.make_new(md, template.prefix):
        template.spare.append(md)
