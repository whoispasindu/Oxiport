"""Finds out what a `Markdown` object does, in the words of the Rust code."""

from __future__ import annotations

import copy
from operator import attrgetter, is_

from . import (
    _place,
    blockparser,
    blockprocessors,
    htmlparser,
    inlinepatterns,
    postprocessors,
    preprocessors,
    serializers,
    treeprocessors,
    util,
)
from ._guard import Guard, copy_of, original, remember, remember_patterns
from ._reader import MODELS, PARSER, Reader, Unknown, find_extensions, read, text_of

try:
    from . import _core

    if not _core.is_home():
        raise ImportError("subinterpreter")
except ImportError as error:
    if "subinterpreter" not in str(error):
        raise
    _core = None


def _version() -> str:
    if _core is not None:
        return _core.__version__
    from importlib.metadata import version

    return version("oxiport-markdown")


VERSION = _version()

TYPE_CHECKING = False
if TYPE_CHECKING:
    from typing import Any

    from .core import Markdown

_HTML_EMPTY = set(serializers.HTML_EMPTY)
_KEPT = (
    "ESCAPED_CHARS",
    "block_level_elements",
    "tab_length",
    "stripTopLevelTags",
    "doc_tag",
    "output_format",
    "serializer",
    "parser",
    "preprocessors",
    "inlinePatterns",
    "treeprocessors",
    "postprocessors",
    "delimiters",
    "htmlStash",
    "references",
)
_get_kept = attrgetter(*_KEPT)
remember(
    util.__name__,
    "STX ETX INLINE_PLACEHOLDER INLINE_PLACEHOLDER_RE AMP_SUBSTITUTE HTML_PLACEHOLDER HTML_PLACEHOLDER_RE "
    "TAG_PLACEHOLDER code_escape nearing_recursion_limit",
)
remember(blockparser.__name__, "util etree")
remember(blockprocessors.__name__, "util etree re")
remember(
    htmlparser.__name__,
    "htmlparser blank_line_re inner_blank_line_re commentclose void_tags tagname_re attr_re inline_endtag_re",
    (htmlparser.htmlparser.HTMLParser, htmlparser.htmlparser.HTMLParser.__mro__[1]),
)
remember_patterns(PARSER, htmlparser.htmlparser)
remember(inlinepatterns.__name__, "util etree entities re dequote bisect_left cast")
remember(postprocessors.__name__, "util re")
remember(preprocessors.__name__, "util HTMLExtractor")
remember(
    serializers.__name__,
    "HTML_EMPTY RE_AMP BOOLEAN_ATTRIBUTES _escape_cdata _escape_attrib _escape_attrib_html _serialize_html "
    "_write_html to_html_string to_xhtml_string",
)
remember(treeprocessors.__name__, "util inlinepatterns isString")

_HELPERS = (
    util.AtomicString,
    util.HtmlStash,
    util.Registry,
    blockparser.BlockParser,
    blockparser.State,
    *htmlparser.HTMLExtractor.__mro__,
    inlinepatterns.Delimiter,
    inlinepatterns.ShiftedMatch,
)


class Setup:
    """What is known about a `Markdown` object, as long as nobody changes it."""

    def __init__(self, md: Markdown) -> None:
        if not _is_plain(md):
            raise Unknown
        self.kept = _get_kept(md)
        self.parser = _parser_kind(md)
        self.registries = _registries(md)
        self.pre, _, _, self.tree, self.post = map(read, self.registries)
        self.data = [dict(registry._data) for registry in self.registries]
        self.priorities = [list(registry._priority) for registry in self.registries]
        reader = Reader(md)
        self.names = _steps(md, self, reader)
        self.blocks = len(self.pre)
        self.is_normalized = any(type(item) is preprocessors.NormalizeWhitespace for item in self.pre)
        self.notes, self.abbreviations = reader.notes, reader.abbreviations
        self.lists, self.emphasis, self.inline = reader.lists, reader.emphasis, reader.inline
        self.items = [item for item, _ in reader.objects]
        self.scratch = [scratch for _, scratch in reader.objects]
        self.found = [vars(item) for item, _ in reader.objects]
        self.saved = [dict(found) for found in self.found]
        self.fence = reader.fence
        self.is_whole = False
        self.values = reader.values
        self.copies = [copy_of(value) for value in self.values]
        self.models = reader.models
        self.guard = Guard(dict.fromkeys((*_HELPERS, *reader.classes)), reader.modules)
        self.plan = _core.Plan(_settings(md, self.names, reader))

    def bind(self, md: Markdown, items: list[Any], kinds: list[type]) -> Setup | None:
        """The same for another object, which was made with the same options and is still new."""
        own = all_items(md)
        if list(map(type, own)) != kinds or [each._priority for each in _registries(md)] != self.priorities:
            return None
        if _parser_kind(md) != self.parser:
            return None
        other = {id(item): mine for item, mine in zip(items, own)}
        for item, mine in zip(items, own):
            if self.notes is not None and getattr(item, "footnotes", None) is self.notes:
                other[id(self.notes)] = mine.footnotes
        setup = copy.copy(self)
        setup.kept = _get_kept(md)
        setup.pre, setup.tree, setup.post = (list(getattr(md, name)) for name in _LISTS)
        setup.registries = _registries(md)
        setup.data = [dict(registry._data) for registry in setup.registries]
        setup.priorities = [list(registry._priority) for registry in setup.registries]
        setup.found = [vars(other[id(item)]) for item in self.items]
        setup.saved = [dict(found) for found in setup.found]
        for name in ("lists", "emphasis", "inline", "fence", "notes"):
            setattr(setup, name, other.get(id(getattr(self, name))))
        for item, mine in zip(items, own):
            if self.abbreviations is not None and getattr(item, "abbrs", None) is self.abbreviations:
                setup.abbreviations = mine.abbrs
        setup.values = [_same_value(value, self, items, own, md) for value in self.values]
        setup.copies = [copy_of(value) for value in setup.values]
        return setup

    def is_current(self, md: Markdown) -> bool:
        """Whether everything still is as it was."""
        return (
            _is_plain(md)
            and all(map(is_, _get_kept(md), self.kept))
            and _parser_kind(md) == self.parser
            and md.parser.blockprocessors is self.registries[1]
            and [registry._data for registry in self.registries] == self.data
            and [registry._priority for registry in self.registries] == self.priorities
            and self.values == self.copies
            and self.are_untouched()
            and self.guard.is_unchanged()
            and serializers.HTML_EMPTY == _HTML_EMPTY
        )

    def has_right_extensions(self) -> bool:
        """Look for the extensions that change fenced code if that was not done, and whether they are as expected."""
        if self.fence is None or self.fence.checked_for_deps:
            return True
        fence, index = self.fence, [found is vars(self.fence) for found in self.found].index(True)
        expected, place = self.items[index], [value is fence.codehilite_conf for value in self.values].index(True)
        find_extensions(fence)
        self.saved[index] = dict(vars(fence))
        self.values[place], self.copies[place] = fence.codehilite_conf, copy_of(fence.codehilite_conf)
        return (fence.codehilite_conf, fence.use_attr_list) == (expected.codehilite_conf, expected.use_attr_list)

    def are_untouched(self) -> bool:
        """Whether the processors have changed only what they use while they work."""
        if self.found == self.saved:
            return True
        for index, (found, saved, scratch) in enumerate(zip(self.found, self.saved, self.scratch)):
            if found != saved:
                if found.keys() - scratch != saved.keys() - scratch:
                    return False
                if any(found[key] != saved[key] for key in found.keys() - scratch):
                    return False
                self.saved[index] = dict(found)
        return True


_LISTS = "preprocessors", "treeprocessors", "postprocessors"


def _registries(md: Markdown) -> tuple[Any, ...]:
    first = md.preprocessors, md.parser.blockprocessors, md.inlinePatterns
    return *first, md.treeprocessors, md.postprocessors


def _parser_kind(md: Markdown) -> tuple[Any, ...]:
    """What tells whether somebody has replaced a part of the parser."""
    parser = md.parser
    state = parser.state
    return type(parser), vars(parser).keys() - {"root"}, parser.md is md, type(state), set(vars(state))


def all_items(md: Markdown) -> list[Any]:
    """All processors of an object, always in the same order."""
    items = [item for registry in _registries(md) for item in registry]
    delimiters = [list(item.delimiters.values()) for item in items if type(item) is inlinepatterns.DelimiterProcessor]
    return items + [each for values in delimiters for each in values]


def _same_value(value: Any, setup: Setup, items: list[Any], own: list[Any], md: Markdown) -> Any:
    """The list or dictionary that is in the same place of another object."""
    if value is setup.values[0]:
        return md.ESCAPED_CHARS
    if value is setup.values[1]:
        return md.block_level_elements
    for item, mine in zip(items, own):
        for name, each in vars(item).items():
            if each is value:
                return vars(mine)[name]
            if name == "footnotes" and each.config is value:
                return mine.footnotes.config
    raise KeyError


def _is_plain(md: Markdown) -> bool:
    """Whether an object works like one of the class `Markdown`."""
    from .core import Markdown

    cls = type(md)
    if cls is not Markdown:
        for each in cls.__mro__[: cls.__mro__.index(Markdown)]:
            if not _OWN_NAMES.isdisjoint(vars(each)):
                return False
    return (
        "is_block_level" not in md.__dict__
        and cls.is_block_level is original(Markdown, "is_block_level")
        and type(md.tab_length) is int
        and type(md.htmlStash) is util.HtmlStash
        and vars(md.htmlStash).keys() == {"html_counter", "rawHtmlBlocks", "tag_counter", "tag_data"}
        and type(md.references) is dict
    )


_OWN_NAMES = {*_KEPT, "lines", "toc", "toc_tokens", "__getattribute__", "__getattr__", "__setattr__"}
_OWN_NAMES -= {"doc_tag"}
_SERIALIZERS = {serializers.to_html_string: "html", serializers.to_xhtml_string: "xhtml"}


def _steps(md: Markdown, setup: Setup, reader: Reader) -> list[str]:
    try:
        reader.settings["rules"] = reader.rules()
        blocks = "blocks"
    except (Unknown, AttributeError, TypeError):
        blocks = ""
    pre = [reader.step(item, "preprocessors") for item in setup.pre]
    tree = [reader.step(item, "treeprocessors") for item in setup.tree]
    post = [reader.step(item, "postprocessors") for item in setup.post]
    serialize = "serialize" if md.serializer in _SERIALIZERS else ""
    unknown = set()
    if not all(post):
        unknown = {"toc"}
    if not serialize:
        unknown = {"toc", "inline"}
    if _SERIALIZERS.get(md.serializer) != md.output_format:
        unknown.add("attributes")
    tree = ["" if name in unknown else name for name in tree]
    return [*pre, blocks, *tree, serialize, *post]


def _settings(md: Markdown, names: list[str], reader: Reader) -> dict[str, Any]:
    if any(type(letter) is not str or len(letter) != 1 for letter in md.ESCAPED_CHARS):
        raise Unknown
    if any(type(tag) is not str for tag in md.block_level_elements) or not 0 < md.tab_length <= 32:
        raise Unknown
    if "hr" not in md.block_level_elements:
        raise Unknown
    return {
        "rules": [],
        "patterns": [],
        "delimiters": [],
        **reader.settings,
        **reader.parts,
        "steps": names,
        "tab": md.tab_length,
        "is_xhtml": md.serializer is serializers.to_xhtml_string,
        "is_stripped": bool(md.stripTopLevelTags),
        "root": text_of(md.doc_tag),
        "escaped": md.ESCAPED_CHARS,
        "block_tags": set(md.block_level_elements),
    }


def find_setup(md: Markdown) -> Setup | None:
    """What is known about an object, or nothing if only the original code can work with it."""
    setup = _place.get(md)
    if setup is not None and setup.is_current(md) and setup.has_right_extensions():
        return setup
    if _core is None:
        return None
    try:
        setup = Setup(md)
    except (Unknown, AttributeError, KeyError, TypeError, UnicodeError, ValueError):
        return None
    if not setup.guard.is_unchanged():
        return None
    if len(MODELS) > 100:
        MODELS.clear()
    MODELS.update(setup.models)
    _place.put(md, setup)
    return setup


def make_new(md: Markdown, prefix: int | None) -> bool:
    """Bring an object back to where it was when it was made, if only the Rust code has used it."""
    setup = _place.get(md)
    if setup is None or not setup.is_whole:
        return False
    md.reset()
    if setup.lists is not None:
        vars(setup.lists).pop("STARTSWITH", None)
    if setup.notes is not None:
        setup.notes.unique_prefix = prefix
    return True
