"""Remembers what a `Markdown` object does, in the words of the Rust code."""

from __future__ import annotations

import operator
from collections.abc import Iterator
from contextlib import contextmanager
from functools import cache
from types import FunctionType
from typing import Any, Callable

from . import block_parser, core, helpers, inline_parser, list_parser, util
from ._guard import Guard, copy_of, is_same, remember, value_of
from ._inline import delimiters, emphasis, links
from ._rules import HELPERS, Unknown, closure, inner_code, possible_kinds, read_blocks, read_inline, read_renderer
from .renderers import html

try:
    from . import _core

    if not _core.is_home():
        raise ImportError("subinterpreter")
except ImportError as error:
    if "subinterpreter" not in str(error):
        raise
    _core = None

_MODULES = (block_parser, core, helpers, inline_parser, list_parser, util, delimiters, emphasis, links, html)
for _module in _MODULES:
    remember(_module.__name__)

_PACKAGE = __name__.rpartition(".")[0]
_KEY = "oxiport"
_SHORT = 400
_TRIES = 2
_NAMES: set[str] = set(_core.NAMES) if _core is not None else set()
_FIELDS = _NAMES | HELPERS
_FREE = {
    "__annotate__",
    "__annotate_func__",
    "__annotations__",
    "__annotations_cache__",
    "__dict__",
    "__doc__",
    "__firstlineno__",
    "__init__",
    "__module__",
    "__orig_bases__",
    "__parameters__",
    "__qualname__",
    "__slotnames__",
    "__static_attributes__",
    "__weakref__",
    "DEFAULT_RULES",
    "SPECIFICATION",
}
_SPECIAL = {"__getattribute__", "__getattr__", "__setattr__"}
_RENDERING = {
    "__bool__",
    "__call__",
    "__len__",
    "_get_method",
    "iter_tokens",
    "register",
    "render_token",
    "render_tokens",
}
_BLOCK = "specification", "rules", "_methods", "block_quote_rules", "list_rules", "max_nested_level"
_INLINE = "specification", "rules", "_methods", "_rule_start_chars", "_max_nested_level"
_get_block, _get_inline = operator.itemgetter(*_BLOCK), operator.itemgetter(*_INLINE)
_STATE_NAMES = {"ref_footnotes", "footnote_indexes", "footnotes", "ref_abbrs", "abbrs_re", "toc_items"}
_STATE_NAMES |= {"__blank_line_starts__", "inline_images"}


def _nothing() -> None:
    return None


def _user_classes(value: Any, base: type, names: set[str]) -> list[type]:
    """The classes before one of the library. They must not change any of some names."""
    cls = type(value)
    if cls is base:
        return []
    if base not in cls.__mro__:
        raise Unknown
    classes = [each for each in cls.__mro__ if each not in base.__mro__]
    for each in classes:
        if not names.isdisjoint(vars(each)) or not _SPECIAL.isdisjoint(vars(each)):
            raise Unknown
    return classes


@cache
def _names_of(cls: type) -> set[str]:
    """What must not be changed in a class and its objects."""
    return set(dir(cls)) - _FREE


def _markdown() -> type:
    return value_of(_PACKAGE + ".markdown", "Markdown")


class Plan:
    """What the Rust code needs to know about an object, as long as nobody changes it."""

    def __init__(self, md: Any) -> None:
        self.renderer, self.block, self.inline = md.renderer, md.block, md.inline
        self.hooks = self._hooks_of(md)
        self.hook_copies = copy_of(self.hooks[0]), copy_of(self.hooks[1]), copy_of(self.hooks[2])
        self.fields = vars(md), vars(self.block), vars(self.inline)
        self.counts = list(map(len, self.fields))
        self.block_state = tuple(map(copy_of, _get_block(self.fields[1])))
        self.inline_state = tuple(map(copy_of, _get_inline(self.fields[2])))
        self.process_text = self.fields[2].get("process_text")
        self.classes: list[tuple[Any, dict[str, Any]]] = []
        self.guard: Guard | None = None
        self.core: Any = None
        self.output = "tokens"
        self.has_calls = False
        self.methods: dict[str, Any] = {}
        self.method_copies: dict[str, Any] = {}
        self.shadows: set[str] = set()
        self.options: Any = None
        self.option_keys: tuple[Any, ...] = ()
        self.earlier: set[int] = set()

    def __reduce__(self) -> tuple[Callable[[], None], tuple[()]]:
        return _nothing, ()

    @staticmethod
    def _hooks_of(md: Any) -> tuple[Any, Any, Any]:
        return md.before_parse_hooks, md.before_render_hooks, md.after_render_hooks

    def read(self, md: Any) -> None:
        """Ask for everything that the Rust code has to know."""
        self._keep_classes(md)
        blocks, modules = read_blocks(self.block, _KEY)
        inline, more = read_inline(self.inline, _KEY)
        modules |= more
        hooks, notes, more = self._read_hooks()
        modules |= more
        makers: tuple[list[str], list[str]] = [], []
        if self.renderer is not None and self._is_html():
            self.output = "html"
            kinds = {*_NAMES.intersection(vars(html.HTMLRenderer)), *possible_kinds(self.inline, modules)}
            makers, more = read_renderer(self.renderer, sorted(kinds))
            modules |= more
            self.has_calls = any(makers)
            self.methods = self.renderer._BaseRenderer__methods
            self.method_copies = dict(self.methods)
            self.shadows = vars(self.renderer).keys() & _FIELDS
        elif self.renderer is not None:
            modules.add(self._other_renderer(inline))
            self.output = "unrendered"
            notes = 0
        if self.output != "html" and any(hooks):
            raise Unknown
        names = [module.__name__ for module in _MODULES]
        self.guard = Guard((*names, _PACKAGE + ".markdown", *sorted(modules)))
        self.core = _core.Plan(blocks, inline, hooks, notes, self.output, makers)

    def _keep_classes(self, md: Any) -> None:
        found = [
            (md, _markdown()),
            (self.block, block_parser.BlockParser),
            (self.inline, inline_parser.InlineParser),
        ]
        for value, base in found:
            names = _names_of(base)
            allowed = {"process_text", "max_nested_level"}
            if not (names - allowed).isdisjoint(vars(value)):
                raise Unknown
            self._keep(_user_classes(value, base, names))

    def _keep(self, classes: list[type]) -> None:
        self.classes += [(vars(cls), dict(vars(cls))) for cls in classes]

    def _is_html(self) -> bool:
        if not isinstance(self.renderer, html.HTMLRenderer):
            return False
        if not _RENDERING.isdisjoint(vars(self.renderer)):
            raise Unknown
        self._keep(_user_classes(self.renderer, html.HTMLRenderer, _RENDERING))
        return True

    def _other_renderer(self, inline: tuple[Any, ...]) -> str:
        """The module of a renderer that takes all tokens at once."""
        cls = type(self.renderer)
        for name, base in (("markdown", "MarkdownRenderer"), ("rst", "RSTRenderer")):
            module = _PACKAGE + ".renderers." + name
            known = value_of(module, base)
            if known is None or not issubclass(cls, known):
                continue
            if name == "rst" and (cls is not known or "footnote" in inline[0] or inline[2]):
                break
            self._keep(_user_classes(self.renderer, known, {"__call__", "__bool__", "__len__"}))
            return module
        raise Unknown

    def _read_hooks(self) -> tuple[list[tuple[int, int] | None], int, set[str]]:
        first, before, after = self.hooks
        if any(type(hooks) is not list for hooks in self.hooks) or first:
            raise Unknown
        modules = set()
        found: list[tuple[int, int] | None] = []
        for hook in before:
            if hook is value_of(_PACKAGE + ".plugins.task_lists", "task_lists_hook"):
                modules.add(_PACKAGE + ".plugins.task_lists")
                found.append(None)
            else:
                found.append(self._toc_levels(hook))
                modules.add(_PACKAGE + ".toc")
        notes = value_of(_PACKAGE + ".plugins.footnotes", "md_footnotes_hook")
        if any(hook is not notes for hook in after):
            raise Unknown
        if after:
            modules.add(_PACKAGE + ".plugins.footnotes")
        return found, len(after), modules

    def _toc_levels(self, hook: Any) -> tuple[int, int]:
        add = value_of(_PACKAGE + ".toc", "add_toc_hook")
        if type(add) is not FunctionType:
            raise Unknown
        names = closure(hook, inner_code(add, "toc_hook"))
        if names is None or names["auto_heading_id"] is not True:
            raise Unknown
        if closure(names["heading_id"], inner_code(add, "heading_id")) is None:
            raise Unknown
        levels = names["min_level"], names["max_level"]
        if any(type(level) is not int or abs(level) > 1000 for level in levels):
            raise Unknown
        return levels

    def used(self) -> set[int]:
        """The numbers of the lists of rules that the original would have made patterns for."""
        return self.earlier if self.core is None else self.earlier.union(self.core.used())

    def lists(self) -> list[list[str]]:
        """The lists of rules of the block parser, by their number."""
        quote, nested = self.block_state[3:5]
        return [
            quote,
            nested,
            [name for name in quote if name not in ("block_quote", "list")],
            [name for name in nested if name not in ("block_quote", "list")],
            [name for name in quote if name != "block_quote"],
            ["blank_line", "indent_code", "fenced_code"],
            ["blank_line", "thematic_break", "fenced_code", "list", "block_html"],
            ["thematic_break", "list"],
        ]

    def is_current(self, md: Any) -> bool:
        """Whether the object still is as it was."""
        block, inline = self.block, self.inline
        fields = self.fields
        if md.renderer is not self.renderer or md.block is not block or md.inline is not inline:
            return False
        if vars(md) is not fields[0] or list(map(len, fields)) != self.counts:
            return False
        try:
            if _get_block(fields[1]) != self.block_state or _get_inline(fields[2]) != self.inline_state:
                return False
        except KeyError:
            return False
        if self._hooks_of(md) != self.hook_copies or fields[2].get("process_text") is not self.process_text:
            return False
        if self.output == "html":
            renderer = vars(self.renderer)
            if self.methods != self.method_copies or renderer.keys() & _FIELDS != self.shadows:
                return False
            if renderer.get("_BaseRenderer__methods") is not self.methods:
                return False
        return all(found == saved or is_same(found, saved) for found, saved in self.classes)

    def is_unchanged(self, md: Any) -> bool:
        """The same for the object and for the library."""
        return self.is_current(md) and self.guard is not None and self.guard.is_unchanged()

    def find_options(self) -> Any:
        """The options of the renderer in the words of the Rust code."""
        fields = vars(self.renderer)
        allowed = fields.get("_allow_harmful_protocols", Unknown)
        keys = (
            fields.get("_escape", Unknown),
            allowed,
            _starts(self.renderer, "SAFE_PROTOCOLS"),
            _starts(self.renderer, "GOOD_DATA_PROTOCOLS"),
        )
        is_fixed = self.options is not None and (allowed is None or type(allowed) in (bool, tuple))
        if is_fixed and all(map(operator.is_, keys, self.option_keys)):
            return self.options
        found = options(self.renderer)
        self.option_keys = keys
        self.options = None if found[4] else found
        return self.options


def options(renderer: Any) -> tuple[bool, list[str] | None, list[str], list[str], list[str]]:
    """Whether to escape, the protocols, and the kinds of tokens that only Python can render now."""
    fields = vars(renderer)
    names = [name for name in _NAMES if name in fields]
    if not HELPERS.isdisjoint(fields.keys() - {"SAFE_PROTOCOLS", "GOOD_DATA_PROTOCOLS"}):
        names = list(_NAMES)
    escape = fields.get("_escape", Unknown)
    if escape is not None and type(escape) not in (bool, int, str):
        names += ["text", "inline_html", "block_html"]
        escape = True
    allowed = _protocols(fields.get("_allow_harmful_protocols", Unknown), (list, tuple, set, frozenset, str))
    safe = _protocols(_starts(renderer, "SAFE_PROTOCOLS"), (tuple,))
    good = _protocols(_starts(renderer, "GOOD_DATA_PROTOCOLS"), (tuple,))
    if allowed is Unknown or safe is Unknown or good is Unknown:
        names += ["link", "image"]
        allowed, safe, good = [], [], []
    return bool(escape), allowed, safe, good, names


def _starts(renderer: Any, name: str) -> Any:
    """A tuple of a renderer, or nothing if the class finds it in another way, such as a property."""
    found = next((vars(cls)[name] for cls in type(renderer).__mro__ if name in vars(cls)), None)
    value = vars(renderer).get(name, found)
    return value if type(value) is tuple and type(found) is tuple else Unknown


def _protocols(value: Any, types: tuple[type, ...]) -> Any:
    """The starts of addresses as a list, or nothing if all are welcome."""
    if value is True:
        return None
    if value is None or value is False:
        return []
    if type(value) not in types:
        return Unknown
    found = list(value)
    if any(type(each) is not str or not _is_text(each) for each in found):
        return Unknown
    return found


def _is_text(value: str) -> bool:
    return value.isascii() or not any("\ud800" <= letter <= "\udfff" for letter in value)


def _has_new_rules(plan: Plan) -> bool:
    block, inline = plan.block, plan.inline
    specification, rules, _, *lists, _ = plan.block_state
    now = [block.specification, block.rules, block.block_quote_rules, block.list_rules]
    return now != [specification, rules, *lists] or (inline.specification, inline.rules) != plan.inline_state[:2]


def _settle(plan: Plan, used: set[int]) -> None:
    """Make the patterns that the original would have made before somebody changed the rules."""
    lists = plan.lists()
    wanted = [plan.block_state[1], *(lists[number] for number in used if number < len(lists))]
    if _KEY in plan.block._Parser__sc:
        with _former(plan.block, *plan.block_state[:2]):
            for rules in wanted:
                plan.block.compile_sc(rules)
    if _KEY in plan.inline._Parser__sc and len(lists) in used:
        with _former(plan.inline, *plan.inline_state[:2]):
            plan.inline.compile_sc()
            if len(lists) + 1 in used:
                plan.inline._get_fast_trigger_chars()


@contextmanager
def _former(parser: Any, specification: dict[str, str], rules: list[str]) -> Iterator[None]:
    """Give a parser the rules that it had before for a moment."""
    now = parser.specification, parser.rules
    parser.specification, parser.rules = specification, rules
    try:
        yield
    finally:
        parser.specification, parser.rules = now


def find_plan(md: Any, size: int) -> Plan | None:
    """What is known about an object, or nothing if only the original code can work with it.

    The original code converts the first text of an object if it is short, because it may be the only one. That takes
    two tries: `Markdown.__call__` asks first, and then `Markdown.parse`.
    """
    used: set[int] = set()
    try:
        compiled = md.block._Parser__sc
        inner = md.inline._Parser__sc
        plan = compiled.get(_KEY) or inner.get(_KEY)
        if type(plan) is not Plan and size < _SHORT and plan != _TRIES:
            compiled[_KEY] = (plan or 0) + 1
            return None
        if type(plan) is Plan:
            if plan.is_current(md):
                return plan if plan.core is not None and plan.guard.is_unchanged() else None
            used = plan.used()
            if used and _has_new_rules(plan):
                _settle(plan, used)
                used = set()
        plan = Plan(md)
        plan.earlier = used
    except (AttributeError, KeyError, TypeError, ValueError, Unknown):
        return None
    if _core is None:
        return None
    try:
        plan.read(md)
    except (AttributeError, KeyError, TypeError, UnicodeError, ValueError, Unknown):
        plan.core = None
    if plan.core is not None and not plan.guard.is_unchanged():
        return None
    if type(compiled) is not dict or type(inner) is not dict:
        return None
    compiled[_KEY] = inner[_KEY] = plan
    return plan if plan.core is not None else None


def is_new(state: core.BlockState) -> bool:
    """Whether a state was not used yet, apart from its references."""
    if type(state) is not core.BlockState or vars(state).keys() != _NEW.keys():
        return False
    env = state.env
    if type(env) is not dict or type(env.get("ref_links")) is not dict or not _STATE_NAMES.isdisjoint(env):
        return False
    fields = {key: value for key, value in vars(state).items() if key not in ("env", "src")}
    return fields == {key: value for key, value in _NEW.items() if key not in ("env", "src")}


_NEW = vars(core.BlockState())
