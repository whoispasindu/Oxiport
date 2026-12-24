"""Finds out which rules and functions of an object are the ones that the Rust code knows."""

from __future__ import annotations

from collections.abc import Iterable
from types import CodeType, FunctionType, MethodType
from typing import Any

from ._guard import original, value_of
from .block_parser import BlockParser
from .core import BaseRenderer, Parser
from .inline_parser import InlineParser
from .renderers.html import HTMLRenderer

_PLUGINS = __name__.rpartition(".")[0] + ".plugins."
_BLOCK = {
    "table": ("table", "TABLE_PATTERN", "parse_table"),
    "nptable": ("table", "NP_TABLE_PATTERN", "parse_nptable"),
    "def_list": ("def_list", "DEF_PATTERN", "parse_def_list"),
    "ref_footnote": ("footnotes", "REF_FOOTNOTE", "parse_ref_footnote"),
    "ref_abbr": ("abbr", "REF_ABBR", "parse_ref_abbr"),
    "block_math": ("math", "BLOCK_MATH_PATTERN", "parse_block_math"),
}
_INLINE = {
    "url_link": ("url", "URL_LINK_PATTERN", "parse_url_link"),
    "strikethrough": ("formatting", "", "parse_strikethrough"),
    "mark": ("formatting", "", "parse_mark"),
    "insert": ("formatting", "", "parse_insert"),
    "superscript": ("formatting", "SUPERSCRIPT_PATTERN", "parse_superscript"),
    "subscript": ("formatting", "SUBSCRIPT_PATTERN", "parse_subscript"),
    "footnote": ("footnotes", "INLINE_FOOTNOTE", "parse_inline_footnote"),
    "inline_math": ("math", "INLINE_MATH_PATTERN", "parse_inline_math"),
    "ruby": ("ruby", "RUBY_PATTERN", "parse_ruby"),
    "inline_spoiler": ("spoiler", "INLINE_SPOILER_PATTERN", "parse_inline_spoiler"),
}
_PATTERNS = {"strikethrough": r"~~(?=[^\s~])", "mark": r"==(?=[^\s=])", "insert": r"\^\^(?=[^\s\^])"}
_RENDERERS = {
    "formatting": ("strikethrough", "mark", "insert", "superscript", "subscript"),
    "footnotes": ("footnote_ref", "footnote_item", "footnotes"),
    "table": ("table", "table_head", "table_body", "table_row", "table_cell"),
    "def_list": ("def_list", "def_list_head", "def_list_item"),
    "abbr": ("abbr",),
    "math": ("block_math", "inline_math"),
    "ruby": ("ruby",),
    "spoiler": ("block_spoiler", "inline_spoiler"),
    "task_lists": ("task_list_item",),
}
_RENDERER_OF = {name: module for module, names in _RENDERERS.items() for name in names}
_ATTRIBUTES = ("render_attrs", "escape_attribute", "_attribute_name_re")
_ADDRESSES = ("sanitize_url", "_allow_harmful_protocols", "SAFE_PROTOCOLS", "GOOD_DATA_PROTOCOLS", *_ATTRIBUTES)
_ESCAPES = ("_escape", "escape_enabled")
_HELPERS = {
    "text": _ESCAPES,
    "link": _ADDRESSES,
    "image": _ADDRESSES,
    "inline_html": (*_ESCAPES, "escape_raw"),
    "block_html": (*_ESCAPES, "escape_raw"),
    "heading": _ATTRIBUTES,
    "list": _ATTRIBUTES,
    "block_code": _ATTRIBUTES,
    "block_math": ("escape_attribute",),
    "inline_math": ("escape_attribute",),
}
_FREE = {"_escape", "_allow_harmful_protocols", "SAFE_PROTOCOLS", "GOOD_DATA_PROTOCOLS"}
HELPERS = {name for names in _HELPERS.values() for name in names} - {"_escape", "_allow_harmful_protocols"}


class Unknown(Exception):
    """The Rust code does not know how to do this."""


def inner_code(function: Any, name: str) -> CodeType | None:
    """The code of a function that another function makes."""
    codes = (each for each in function.__code__.co_consts if isinstance(each, CodeType))
    return next((code for code in codes if code.co_name == name), None)


def closure(function: Any, code: CodeType | None) -> dict[str, Any] | None:
    """The variables of a function that has a certain code, or nothing if it has another one."""
    if type(function) is not FunctionType or function.__code__ is not code or code is None:
        return None
    if function.__defaults__ or function.__kwdefaults__:
        return None
    return {name: cell.cell_contents for name, cell in zip(code.co_freevars, function.__closure__ or ())}


_RULE = inner_code(Parser.register, "<lambda>")
_METHOD = inner_code(BaseRenderer.register, "<lambda>")


def _is_registered(function: Any, parser: Any, module: str, name: str) -> bool:
    found = closure(function, _RULE)
    return found is not None and found["self"] is parser and found["func"] is value_of(_PLUGINS + module, name)


def _is_method(function: Any, parser: Any, cls: type, name: str) -> bool:
    return (
        type(function) is MethodType
        and function.__self__ is parser
        and function.__func__ is original(cls, "parse_" + name)
    )


def _check_all(parser: Any, cls: type, names: Iterable[str], known: dict[str, tuple[str, str, str]]) -> set[str]:
    """Look at the patterns and functions of some rules. Gives the plugins that they come from."""
    modules = set()
    standard = original(cls, "SPECIFICATION")
    for name in names:
        method, pattern = parser._methods[name], parser.specification[name]
        if name in standard:
            if pattern != standard[name] or not _is_method(method, parser, cls, name):
                raise Unknown
            continue
        module, constant, function = known[name]
        if pattern != (value_of(_PLUGINS + module, constant) if constant else _PATTERNS[name]) or not _is_registered(
            method, parser, module, function
        ):
            raise Unknown
        modules.add(_PLUGINS + module)
    return modules


def _check_names(rules: Any) -> None:
    if type(rules) is not list or len(set(rules)) != len(rules) or not set(rules) - {"block_quote", "list"}:
        raise Unknown


def _check_level(level: Any) -> int:
    if type(level) is not int or not 0 < level <= 50:
        raise Unknown
    return level


def _check_compiled(parser: Any, key: str) -> None:
    """Look whether a parser still uses patterns that it made for other rules."""
    for name, compiled in parser._Parser__sc.copy().items():
        if name == key:
            continue
        rules = parser.rules if name == "$" else name.split("|")
        pattern = "|".join(f"(?P<{rule}>{parser.specification[rule]})" for rule in rules)
        if compiled.pattern != pattern:
            raise Unknown


def read_blocks(block: BlockParser, key: str) -> tuple[tuple[Any, ...], set[str]]:
    """The rules of a block parser, and the modules that it uses."""
    lists = block.rules, block.block_quote_rules, block.list_rules
    for rules in lists:
        _check_names(rules)
    if "fenced_directive" in block.specification:
        raise Unknown
    _check_compiled(block, key)
    names = dict.fromkeys((*original(BlockParser, "SPECIFICATION"), *block.rules, *lists[1], *lists[2]))
    quote = block._methods["block_quote"]
    has_spoiler = _is_registered(quote, block, "spoiler", "parse_block_spoiler")
    if has_spoiler:
        del names["block_quote"]
        if block.specification["block_quote"] != original(BlockParser, "SPECIFICATION")["block_quote"]:
            raise Unknown
    modules = _check_all(block, BlockParser, names, _BLOCK)
    if has_spoiler:
        modules.add(_PLUGINS + "spoiler")
    return (*lists, _check_level(block.max_nested_level), has_spoiler), modules


def read_inline(inline: InlineParser, key: str) -> tuple[tuple[Any, ...], set[str]]:
    """The rules of an inline parser, and the modules that it uses."""
    _check_names(inline.rules)
    if inline._rule_start_chars:
        raise Unknown
    _check_compiled(inline, key)
    names = list(inline.rules)
    chars = inline._fast_trigger_chars
    known = value_of(InlineParser.__module__, "_KNOWN_RULE_START_CHARS")
    if chars is not None and chars != set().union(*(known[name] for name in names)):
        raise Unknown
    rules = list(names)
    if "linebreak" in names and inline.specification["linebreak"] == InlineParser.HARD_LINEBREAK:
        if not _is_method(inline._methods["linebreak"], inline, InlineParser, "linebreak"):
            raise Unknown
        rules[names.index("linebreak")] = "hard_linebreak"
        names.remove("linebreak")
    modules = _check_all(inline, InlineParser, names, _INLINE)
    process = vars(inline).get("process_text")
    if process is not None:
        expected = value_of(_PLUGINS + "abbr", "process_text")
        if type(process) is not MethodType or process.__func__ is not expected or process.__self__ is not inline:
            raise Unknown
        modules.add(_PLUGINS + "abbr")
    return (rules, _check_level(inline._max_nested_level), process is not None), modules


def possible_kinds(inline: InlineParser, modules: set[str]) -> list[str]:
    """The kinds of tokens that the rules of an object can make."""
    names = [name for name in inline.rules if name in _RENDERERS["formatting"]]
    for module in modules - {_PLUGINS + "formatting"}:
        names += _RENDERERS.get(module.rpartition(".")[2], ())
    return names


def read_renderer(renderer: HTMLRenderer, names: Iterable[str]) -> tuple[tuple[list[str], list[str]], set[str]]:
    """The kinds of tokens that methods and registered functions in Python render, and the modules that are in use."""
    fields = vars(renderer)
    found_in_class: dict[str, Any] = {}
    for each in reversed(type(renderer).__mro__):
        found_in_class.update(vars(each))
    methods, registered, modules = [], [], set()

    def is_pristine(name: str) -> bool:
        if name in _FREE:
            return True
        return name not in fields and found_in_class.get(name) is original(HTMLRenderer, name)

    for name in names:
        is_known = all(map(is_pristine, _HELPERS.get(name, ())))
        if name in fields or name in found_in_class:
            if not is_known or name not in vars(HTMLRenderer) or not is_pristine(name):
                is_simple = name not in found_in_class or type(found_in_class[name]) is FunctionType
                (methods if is_simple else registered).append(name)
            continue
        found = closure(renderer._BaseRenderer__methods.get(name), _METHOD)
        module = _PLUGINS + _RENDERER_OF.get(name, "")
        expected = value_of(module, "render_" + name)
        if not is_known or found is None or found["self"] is not renderer or found["method"] is not expected:
            registered.append(name)
        else:
            modules.add(module)
    return (methods, registered), modules
