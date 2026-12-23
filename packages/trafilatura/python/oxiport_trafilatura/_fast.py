"""Runs the extraction in Rust. Everything unusual is left to the original Python code."""

import json
import logging
from collections.abc import Mapping
from importlib import import_module
from operator import is_
from types import ModuleType
from typing import Any
from urllib.parse import urljoin

from lxml.etree import (
    Element,
    ElementDefaultClassLookup,
    SubElement,
    XMLParser,
    XMLSyntaxError,
    XPath,
    _Element,
    fromstring,
    tostring,
)
from lxml.html import HtmlElement, XHTMLParser

from . import _core, settings, utils, xml
from .baseline import _discourse_texts, _render_text, _walk_json
from .deduplication import LRUCache, duplicate_test
from .settings import Extractor
from .utils import get_html_parser, safe_relative_url
from .xml import _UNESCAPED_BRACKET_RE, Part

__all__ = ["Part", "extract", "is_unchanged", "watch"]

MODULES = [
    import_module(f".{name}", __package__)
    for name in (
        "baseline",
        "deduplication",
        "external",
        "htmlprocessing",
        "justext_lite",
        "main_extractor",
        "readability_lxml",
        "settings",
        "utils",
        "xml",
        "xpaths",
    )
]
IGNORED = {"__builtins__", "TEI_DTD", "html5", "use_config"}
IN_ANY_ORDER = (settings.MANUALLY_CLEANED, settings.MANUALLY_STRIPPED)
FOCUSES = ("balanced", "precision", "recall")
TEXT_FORMATS = ("csv", "json", "markdown", "txt")

_HAS_NAMESPACE = XPath("boolean(//*[namespace-uri()] | //@*[namespace-uri()])")
_HAS_EMPTY_TEXT = XPath("//text()=''")

_watched: list[tuple[Mapping[str, Any], list[str], list[Any]]] = []
_containers: dict[int, tuple[Any, Any]] = {}
_loggers: list[logging.Logger] = []


def watch(*modules: ModuleType) -> None:
    """Remember what the modules of the original hold, to see later whether somebody has replaced a part."""
    modules = (*modules, *MODULES)
    classes = {value for module in modules for value in vars(module).values() if _is_ours(value)}
    for namespace in map(vars, (*modules, *classes)):
        names = [name for name in namespace if name not in IGNORED and not name.startswith(("__annot", "__cached__"))]
        values = [namespace[name] for name in names]
        _watched.append((namespace, names, values))
        containers = [value for value in values if type(value) in (dict, list, set)]
        _containers.update((id(value), (value, _copy(value))) for value in containers)
        _loggers.extend(value for value in values if type(value) is logging.Logger)


def _is_ours(value: Any) -> bool:
    return isinstance(value, type) and value.__module__.startswith(f"{__package__}.")


def _copy(value: Any) -> Any:
    return frozenset(value) if any(value is known for known in IN_ANY_ORDER) else value.copy()


def is_unchanged() -> bool:
    """Whether all functions and settings are still those of the original."""
    return (
        bool(_watched)
        and all(all(map(is_, map(namespace.get, names), values)) for namespace, names, values in _watched)
        and all(value == copy or type(copy) is frozenset and set(value) == copy for value, copy in _containers.values())
        and not any(logger.isEnabledFor(logging.DEBUG) for logger in _loggers)
    )


def _serialize(tree: _Element) -> str:
    if "xhtml" in (tree.getroottree().docinfo.public_id or "").lower():
        tree = tree.__copy__()
    return tostring(tree, encoding="unicode", with_tail=False)


def _options(options: Extractor, url: str | None) -> dict[str, Any] | None:
    flags = {name: getattr(options, name) for name in ("fast", "comments", "formatting", "links", "images", "tables")}
    size = options.min_extracted_size
    if (
        type(options) is not Extractor
        or any(type(flag) is not bool for flag in flags.values())
        or not isinstance(options.dedup, bool | LRUCache)
        or options.focus not in FOCUSES
        or type(size) is not int
        or abs(size) >= 2**62
        or type(options.url) not in (str, type(None))
        or options.url != url
    ):
        return None
    return {**flags, "deduplicate": bool(options.dedup), "focus": options.focus, "min_extracted": size, "url": url}


def extract(tree: HtmlElement, options: Extractor, url: str | None, parts: bool, trees: bool) -> tuple[Any, ...] | None:
    """`trafilatura_sequence` in Rust, or None if the original code has to do it.

    With `parts` the bodies come as `Part`, which holds the text of the output, for the formats that need only that.
    """
    plain = _options(options, url)
    if plain is None or type(tree) is not HtmlElement or tree.getparent() is not None or tree.tail is not None:
        return None
    parts = parts and options.format in TEXT_FORMATS or options.format == "python"
    parts = parts and not options.max_tree_size and not options.dedup
    trees = trees or not parts
    formatting = options.formatting and options.format != "json"
    try:
        source = _serialize(tree)
        if _HAS_EMPTY_TEXT(tree) or ("xmlns" in source or "xml:" in source) and _HAS_NAMESPACE(tree):
            return None
        found = _core.extract(source, _helpers(options), wanted=(trees, parts, formatting), **plain)
        if found is None:
            return None
        text, comments, *bodies = found
        results = [_part(*body) if parts else _build(body[2]) for body in bodies]
    except (UnicodeError, XMLSyntaxError):
        return None
    return results[0], text, results[1], comments


def _html_builder() -> XHTMLParser:
    parser = XHTMLParser(huge_tree=True, resolve_entities=False)
    parser.set_element_class_lookup(ElementDefaultClassLookup(element=HtmlElement))
    return parser


def _build(tree: tuple[str, str | None, list[tuple[int, bool]], bool] | None) -> _Element | None:
    if tree is None:
        return None
    source, tail, empty, is_html = tree
    parser = _html_builder() if is_html else XMLParser(huge_tree=True, resolve_entities=False)
    body = fromstring(source, parser)
    body.tail = tail
    if empty:
        elements = list(body.iter())
        for place, is_text in empty:
            setattr(elements[place], "text" if is_text else "tail", "")
    return body


def _part(text: str, warnings: list[tuple[bool, str, list[tuple[str, str]]]], tree: Any) -> Part:
    return Part(text, [(no_target, link, dict(attributes)) for no_target, link, attributes in warnings], _build(tree))


class HELPERS:
    """The functions that Rust calls for what only Python can answer."""

    urljoin = staticmethod(urljoin)
    safe_relative_url = staticmethod(safe_relative_url)
    unescape_text = staticmethod(xml._unescape_text)
    escape_and_convert_math = staticmethod(xml._escape_and_convert_math)

    @staticmethod
    def escape_brackets(text: str) -> str:
        """Escape the brackets of a text with code spans."""
        return _UNESCAPED_BRACKET_RE.sub(lambda match: match[1] or f"\\{match[3]}", text)

    @staticmethod
    def reparse(summary: str) -> tuple[str, str | None]:
        """Let lxml read the summary of readability."""
        tree = utils.fromstring(summary.encode(), parser=get_html_parser())
        return _serialize(tree), tree.tail

    @staticmethod
    def embedded_texts(scripts: list[str], preloaded: str | None) -> tuple[list[str], list[str]]:
        """The texts in the JSON of a page: bodies and teasers."""
        bodies: list[str] = []
        teasers: list[str] = []
        for script in scripts:
            try:
                _walk_json(json.loads(script, strict=False), bodies, teasers)
            except Exception:
                continue
        if preloaded is not None:
            page = Element("div")
            SubElement(page, "div", {"id": "data-preloaded", "data-preloaded": preloaded})
            bodies.extend(_discourse_texts(page))
        return list(map(_render_text, bodies)), list(map(_render_text, teasers))


def _helpers(options: Extractor) -> HELPERS | type[HELPERS]:
    if not options.dedup:
        return HELPERS

    def is_duplicate(text: str) -> bool:
        element = Element("p")
        element.text = text
        return duplicate_test(element, options)

    helpers = HELPERS()
    helpers.is_duplicate = is_duplicate
    return helpers
