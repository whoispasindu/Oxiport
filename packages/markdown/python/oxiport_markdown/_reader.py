"""Reads the processors of a `Markdown` object, and puts them in the words of the Rust code."""

from __future__ import annotations

import html
import re
import sys

from . import (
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

TYPE_CHECKING = False
if TYPE_CHECKING:
    from collections.abc import Callable
    from typing import Any

    from .core import Markdown

PARSER = "html.parser"
MODELS: dict[tuple[int, str], Markdown] = {}
_HTML_EMPTY = set(serializers.HTML_EMPTY)
_AMPERSAND = util.AMP_SUBSTITUTE + "para;"
BASE = [
    module.__name__
    for module in (
        util,
        blockparser,
        blockprocessors,
        htmlparser,
        inlinepatterns,
        postprocessors,
        preprocessors,
        serializers,
        treeprocessors,
    )
] + [PARSER]

_RULES = {
    "blockprocessors.EmptyBlockProcessor": "empty",
    "blockprocessors.ListIndentProcessor": "indent",
    "blockprocessors.CodeBlockProcessor": "code",
    "blockprocessors.HashHeaderProcessor": "hash_header",
    "blockprocessors.SetextHeaderProcessor": "setext_header",
    "blockprocessors.HRProcessor": "line",
    "blockprocessors.OListProcessor": "ordered",
    "blockprocessors.UListProcessor": "unordered",
    "blockprocessors.BlockQuoteProcessor": "quote",
    "blockprocessors.ReferenceProcessor": "reference",
    "blockprocessors.ParagraphProcessor": "paragraph",
    "extensions.sane_lists.SaneOListProcessor": "sane_ordered",
    "extensions.sane_lists.SaneUListProcessor": "sane_unordered",
    "extensions.def_list.DefListIndentProcessor": "definition_indent",
    "extensions.def_list.DefListProcessor": "definition",
    "extensions.tables.TableProcessor": "table",
    "extensions.admonition.AdmonitionProcessor": "admonition",
    "extensions.footnotes.FootnoteBlockProcessor": "footnote",
    "extensions.footnotes.FootnoteReferenceProcessor": "note_reference",
    "extensions.abbr.AbbrBlockprocessor": "abbreviation",
    "extensions.md_in_html.MarkdownInHtmlProcessor": "html",
}
_STEPS = {
    "preprocessors.NormalizeWhitespace": "normalize",
    "preprocessors.HtmlBlockPreprocessor": "html",
    "extensions.md_in_html.HtmlBlockPreprocessor": "html_extra",
    "extensions.fenced_code.FencedBlockPreprocessor": "fences",
    "treeprocessors.InlineProcessor": "inline",
    "treeprocessors.PrettifyTreeprocessor": "prettify",
    "treeprocessors.UnescapeTreeprocessor": "unescape",
    "extensions.attr_list.AttrListTreeprocessor": "attributes",
    "extensions.footnotes.FootnoteTreeprocessor": "notes",
    "extensions.footnotes.FootnoteReorderingProcessor": "reorder",
    "extensions.footnotes.FootnotePostTreeprocessor": "duplicates",
    "extensions.abbr.AbbrTreeprocessor": "abbreviations",
    "extensions.toc.TocTreeprocessor": "toc",
    "extensions.codehilite.HiliteTreeprocessor": "highlight",
    "postprocessors.RawHtmlPostprocessor": "raw_html",
    "extensions.md_in_html.MarkdownInHTMLPostprocessor": "raw_html",
    "postprocessors.AndSubstitutePostprocessor": "ampersand",
    "extensions.footnotes.FootnotePostprocessor": "post_notes",
}
_PATTERNS = {
    ("BacktickInlineProcessor", inlinepatterns.BACKTICK_RE): "backtick",
    ("EscapeInlineProcessor", inlinepatterns.ESCAPE_RE): "escape",
    ("ReferenceInlineProcessor", inlinepatterns.REFERENCE_RE): "reference",
    ("LinkInlineProcessor", inlinepatterns.LINK_RE): "link",
    ("ImageInlineProcessor", inlinepatterns.IMAGE_LINK_RE): "image_link",
    ("ImageReferenceInlineProcessor", inlinepatterns.IMAGE_REFERENCE_RE): "image_reference",
    ("ShortReferenceInlineProcessor", inlinepatterns.REFERENCE_RE): "short_reference",
    ("ShortImageReferenceInlineProcessor", inlinepatterns.IMAGE_REFERENCE_RE): "short_image_reference",
    ("AutolinkInlineProcessor", inlinepatterns.AUTOLINK_RE): "autolink",
    ("AutomailInlineProcessor", inlinepatterns.AUTOMAIL_RE): "automail",
    ("SubstituteTagInlineProcessor", inlinepatterns.LINE_BREAK_RE): "line_break",
    ("SubstituteTagInlineProcessor", r"\n"): "newline",
    ("HtmlInlineProcessor", inlinepatterns.HTML_RE): "html",
    ("HtmlInlineProcessor", inlinepatterns.ENTITY_RE): "entity",
    ("FootnoteInlineProcessor", r"\[\^([^\]]*)\]"): "footnote",
}
_SCRATCH = {
    "ordered": {"STARTSWITH"},
    "unordered": {"STARTSWITH"},
    "sane_ordered": {"STARTSWITH"},
    "sane_unordered": {"STARTSWITH"},
    "table": {"border", "separator"},
    "inline": {"stashed_nodes", "ancestors", "parent_map"},
    "abbreviations": {"RE"},
    "duplicates": {"offset"},
    "backtick": {"runs"},
    **dict.fromkeys(
        ("link", "image_link", "reference", "image_reference", "short_reference", "short_image_reference"),
        {"_bracket_data", "_bracket_start", "_bracket_ends"},
    ),
    "emphasis": {
        "regions",
        "cache",
        "positions",
        "cache_index",
        "cache_pos",
        "remainder",
        "breaks",
        "breaks_nodes",
        "breaks_seen",
    },
}


class Unknown(Exception):
    """Something that only the original code can do."""


class Reader:
    """Reads the processors of one `Markdown` object."""

    def __init__(self, md: Markdown) -> None:
        self.md = md
        self.modules = dict.fromkeys(BASE)
        self.classes: list[type] = []
        self.objects: list[tuple[Any, set[str]]] = []
        self.values: list[Any] = [md.ESCAPED_CHARS, md.block_level_elements]
        self.models: dict[tuple[int, str], Markdown] = {}
        self.notes: Any = None
        self.abbreviations: Any = None
        self.emphasis: Any = None
        self.lists: Any = None
        self.inline: Any = None
        self.fence: Any = None
        self.settings: dict[str, Any] = {"slug": None, "highlight": None, "fence": None}
        self.parts: dict[str, dict[str, Any]] = {"notes": {}, "toc": {}, "fences": {}}

    def name(self, item: Any, names: dict[str, str]) -> str:
        """The name of a processor of a known class."""
        cls = type(item)
        prefix, _, module = cls.__module__.partition(".")
        name = names.get(f"{module}.{cls.__qualname__}")
        if name is None or prefix != __package__:
            raise Unknown
        self.modules[cls.__module__] = None
        return name

    def model(self, module: str) -> Markdown:
        """A new object with an extension, to compare with."""
        key = self.md.tab_length, module
        if key not in self.models:
            self.models[key] = MODELS.get(key) or make_model(*key)
        return self.models[key]

    def check(self, item: Any, model: Any, name: str, special: tuple[str, ...] = ()) -> None:
        """Make sure that nobody has changed a processor after it was made."""
        found, expected, other = vars(item), vars(model), self.model(self.module)
        skipped = _SCRATCH.get(name, set()).union(special)
        if found.keys() - skipped != expected.keys() - skipped:
            raise Unknown
        pairs = {id(other): self.md, id(other.parser): self.md.parser}
        pairs[id(other.inlinePatterns)] = self.md.inlinePatterns
        for key in expected.keys() - skipped:
            value, wanted = found[key], expected[key]
            if id(wanted) in pairs:
                is_right = value is pairs[id(wanted)]
            else:
                is_right = value is wanted or (type(value) is type(wanted) and value == wanted)
            if not is_right:
                raise Unknown
        self.objects.append((item, _SCRATCH.get(name, set())))
        self.classes += type(item).__mro__

    def like(self, item: Any, name: str, registry: str, special: tuple[str, ...] = ()) -> None:
        """Compare a processor with a new one of the same class."""
        self.module = type(item).__module__
        if name == "newline":
            self.module = f"{__package__}.extensions.nl2br"
        md = self.model(self.module)
        holder = md.parser.blockprocessors if registry == "blockprocessors" else getattr(md, registry)
        pattern = getattr(item, "pattern", None)
        for model in holder:
            if type(model) is type(item) and getattr(model, "pattern", None) == pattern:
                self.check(item, model, name, special)
                return
        raise Unknown

    def use_notes(self, extension: Any) -> None:
        """Take the settings of the footnotes. All their processors have to belong together."""
        from .extensions.footnotes import FootnoteExtension

        if self.notes is None and type(extension) is FootnoteExtension:
            if vars(extension).keys() != vars(FootnoteExtension()).keys() | {"parser", "md"}:
                raise Unknown
            self.notes = extension
            self.objects.append((extension, vars(extension).keys() - {"parser", "md", "config"}))
            self.modules[f"{__package__}.extensions"] = None
            self.values.append(extension.config)
            self.classes += FootnoteExtension.__mro__
            self.parts["notes"] = _notes(extension, self.md)
        elif self.notes is not extension or extension is None:
            raise Unknown

    def use_abbreviations(self, abbreviations: Any) -> None:
        """Take the abbreviations, which both processors have to share."""
        if self.abbreviations is None and type(abbreviations) is dict:
            self.abbreviations = abbreviations
        elif self.abbreviations is not abbreviations:
            raise Unknown

    def rule(self, item: Any) -> str:
        """The name of a block processor."""
        name = self.name(item, _RULES)
        special: tuple[str, ...] = ()
        if name == "footnote":
            special = ("footnotes",)
            self.use_notes(item.footnotes)
        elif name == "abbreviation":
            special = ("abbrs",)
            self.use_abbreviations(item.abbrs)
        elif name == "table":
            special = ("config",)
            self.values.append(item.config)
            if item.config.get("use_align_attribute", False):
                self.like(item, name, "blockprocessors", special)
                return "table_align"
        elif name.endswith("ordered"):
            if self.lists is None and name.endswith("unordered"):
                raise Unknown
            self.lists = item if self.lists is None else self.lists
        self.like(item, name, "blockprocessors", special)
        return name

    def rules(self) -> list[str]:
        """The names of all block processors."""
        parser = self.md.parser
        if type(parser) is not blockparser.BlockParser or vars(parser).keys() - {"root"} != _PARSER_NAMES:
            raise Unknown
        if parser.md is not self.md or type(parser.state) is not blockparser.State:
            raise Unknown
        return [self.rule(item) for item in read(parser.blockprocessors)]

    def pattern(self, item: Any) -> str:
        """The name of an inline pattern."""
        cls = type(item)
        if cls is inlinepatterns.DelimiterProcessor:
            self.delimiters(item)
            return "emphasis"
        name = _PATTERNS.get((cls.__name__, getattr(item, "pattern", None)))
        if name is None:
            raise Unknown
        if name == "footnote":
            self.name(item, {"extensions.footnotes.FootnoteInlineProcessor": name})
            self.use_notes(item.footnotes)
            self.like(item, name, "inlinePatterns", ("footnotes",))
        elif cls.__module__ != inlinepatterns.__name__:
            raise Unknown
        else:
            self.like(item, name, "inlinePatterns")
        return name

    def delimiters(self, item: Any) -> None:
        """Check the processor for `*` and `_`."""
        self.module = inlinepatterns.__name__
        self.check(
            item, self.model(self.module).delimiters, "emphasis", ("tokens", "delimiters", "pattern", "compiled_re")
        )
        found = [(token, item.delimiters[token].smart) for token in item.tokens]
        for token, is_smart in found:
            expected = vars(inlinepatterns.Delimiter(token, "strong,em", is_smart, False))
            is_right = type(item.delimiters[token]) is inlinepatterns.Delimiter and token in ("*", "_")
            if not is_right or vars(item.delimiters[token]) != expected or type(is_smart) is not bool:
                raise Unknown
            self.objects.append((item.delimiters[token], {"stack", "searched"}))
        self.values += [item.tokens, item.delimiters]
        pattern = "|".join(re.escape(token) for token in item.tokens)
        is_known = item.delimiters.keys() == set(item.tokens) and len(found) == len(set(item.tokens))
        if self.emphasis is not None or not found or not is_known or item.pattern != pattern:
            raise Unknown
        if item.compiled_re != re.compile(pattern, re.DOTALL | re.UNICODE):
            raise Unknown
        self.emphasis = item
        self.settings["delimiters"] = [(ord(token), is_smart) for token, is_smart in found]

    def step(self, item: Any, registry: str) -> str:
        """The name of a pre-, tree- or postprocessor, or nothing if it is not known."""
        try:
            name = self.name(item, _STEPS)
            special: tuple[str, ...] = ()
            if name in ("notes", "reorder", "duplicates", "post_notes"):
                special = ("footnotes",)
                self.use_notes(item.footnotes)
            elif name == "abbreviations":
                special = ("abbrs",)
                self.use_abbreviations(item.abbrs)
            elif name in ("toc", "highlight", "fences"):
                special = tuple(vars(item).keys() | _SPECIAL[name])
                getattr(self, name)(item)
            elif name == "html_extra":
                self.classes += vars(sys.modules[type(item).__module__])["HTMLExtractorExtra"].__mro__
            elif name == "inline":
                self.helper("inline", item)
                self.helper("unescape")
                self.inline = item
                self.settings["patterns"] = [self.pattern(each) for each in read(self.md.inlinePatterns)]
            self.like(item, name, registry, special)
        except (Unknown, AttributeError, TypeError, ValueError):
            return ""
        return name

    def helper(self, name: str, expected: Any = None) -> None:
        """Check a treeprocessor that other code looks up by its name."""
        if name not in self.md.treeprocessors:
            raise Unknown
        item = self.md.treeprocessors[name]
        if self.name(item, _STEPS) != name or expected not in (None, item):
            raise Unknown
        self.like(item, name, "treeprocessors")

    def toc(self, item: Any) -> None:
        """Take the settings of the table of contents."""
        from .extensions import toc

        if vars(item).keys() != _SPECIAL["toc"] or item.md is not self.md or type(item.sep) is not str:
            raise Unknown
        if item.header_rgx != re.compile("[Hh][123456]") or not {item.toc_top, item.toc_bottom} <= set(range(100)):
            raise Unknown
        if item.slugify not in (toc.slugify, toc.slugify_unicode) or not 0 <= item.base_level < 100:
            raise Unknown
        has_prettify = "prettify" in self.md.treeprocessors
        if has_prettify:
            self.helper("prettify")
        self.parts["toc"] = _toc(item, has_prettify)
        slugify, separator = item.slugify, item.sep
        self.settings["slug"] = lambda name: slugify(html.unescape(name), separator)

    def highlight(self, item: Any) -> None:
        """Prepare the function that highlights a block of code."""
        if vars(item).keys() != {"md", "config"} or item.md is not self.md or type(item.config) is not dict:
            raise Unknown
        if not _is_simple(item.config):
            raise Unknown
        self.values.append(item.config)
        self.settings["highlight"] = _highlighter(item)

    def fences(self, item: Any) -> None:
        """Take the settings of fenced code. The original looks for other extensions once."""
        if vars(item).keys() != _SPECIAL["fences"] or item.md is not self.md:
            raise Unknown
        if item.bool_options != ["linenums", "guess_lang", "noclasses", "use_pygments"]:
            raise Unknown
        find_extensions(item)
        conf = item.codehilite_conf
        if not _is_simple(conf):
            raise Unknown
        self.values += [conf, item.config, item.bool_options]
        self.fence = item
        self.parts["fences"] = {
            "prefix": text_of(item.config.get("lang_prefix", "language-")),
            "has_attributes": bool(item.use_attr_list),
            "is_highlighted": bool(conf and conf["use_pygments"]),
        }
        self.settings["fence"] = _fence(item)


_PARSER_NAMES = {"blockprocessors", "state", "md"}
_SPECIAL = {
    "toc": {
        "md",
        "marker",
        "title",
        "base_level",
        "slugify",
        "sep",
        "toc_class",
        "title_class",
        "use_anchors",
        "anchorlink_class",
        "use_permalinks",
        "permalink_class",
        "permalink_title",
        "permalink_leading",
        "header_rgx",
        "toc_top",
        "toc_bottom",
    },
    "highlight": {"md", "config"},
    "fences": {"md", "config", "checked_for_deps", "codehilite_conf", "use_attr_list", "bool_options"},
}


def make_model(tab_length: int, module: str) -> Markdown:
    """A new object that nobody has changed, with the extension of a module."""
    md = make_hidden({"tab_length": tab_length})
    if ".extensions." in module:
        sys.modules[module].makeExtension().extendMarkdown(md)
    return md


def make_hidden(options: dict[str, Any]) -> Markdown:
    """An object that no other code gets to see."""
    from .core import Hidden

    return Hidden(**options)


def read(registry: Any) -> list[Any]:
    """What is in a registry."""
    if type(registry) is not util.Registry or vars(registry).keys() != {"_data", "_priority", "_is_sorted"}:
        raise Unknown
    return list(registry)


def text_of(value: Any) -> str:
    if type(value) is not str:
        raise Unknown
    return value


def _template(value: Any) -> str:
    """A text with at most one place for a number."""
    if type(value) is not str or value.count("{") != value.count("}") or value.count("{") > 1:
        raise Unknown
    if "{" in value and "{}" not in value:
        raise Unknown
    return value


def _notes(extension: Any, md: Markdown) -> dict[str, Any]:
    get = extension.getConfig
    separator = text_of(get("SEPARATOR"))
    if extension.parser is not md.parser or not separator or any(letter.isalnum() for letter in separator):
        raise Unknown
    return {
        "marker": text_of(get("PLACE_MARKER")),
        "separator": separator,
        "backlink_text": text_of(get("BACKLINK_TEXT")),
        "backlink_title": _template(get("BACKLINK_TITLE")),
        "superscript": _template(get("SUPERSCRIPT_TEXT")),
        "is_definition_order": bool(get("USE_DEFINITION_ORDER")),
    }


def _toc(item: Any, has_prettify: bool) -> dict[str, Any]:
    permalink = item.use_permalinks
    if permalink is True:
        permalink = _AMPERSAND
    elif permalink is False:
        permalink = None
    elif permalink is not None:
        permalink = text_of(permalink)
    return {
        "marker": text_of(item.marker),
        "title": text_of(item.title),
        "title_class": text_of(item.title_class),
        "toc_class": text_of(item.toc_class),
        "anchor_class": text_of(item.anchorlink_class) if item.use_anchors else None,
        "permalink": permalink,
        "permalink_class": text_of(item.permalink_class),
        "permalink_title": text_of(item.permalink_title),
        "is_permalink_first": bool(item.permalink_leading),
        "base_level": item.base_level,
        "top": item.toc_top,
        "bottom": item.toc_bottom,
        "has_prettify": has_prettify,
    }


def _is_simple(options: dict[str, Any]) -> bool:
    """Whether options for Pygments have no objects of the program in them, which could notice how they are used."""
    return all(value is None or type(value) in (str, int, bool, float) for value in options.values())


def _highlighter(item: Any) -> Callable[[str], str]:
    from .extensions import codehilite

    def highlight(text: str) -> str:
        config = item.config.copy()
        style = config.pop("pygments_style", "default")
        code = codehilite.CodeHilite(item.code_unescape(text), tab_length=item.md.tab_length, style=style, **config)
        return code.hilite()

    return highlight


def find_extensions(item: Any) -> None:
    from .extensions.attr_list import AttrListExtension
    from .extensions.codehilite import CodeHiliteExtension

    if not item.checked_for_deps:
        for extension in item.md.registeredExtensions:
            if isinstance(extension, CodeHiliteExtension):
                item.codehilite_conf = extension.getConfigs()
            if isinstance(extension, AttrListExtension):
                item.use_attr_list = True
        item.checked_for_deps = True


def _fence(item: Any) -> Callable[[str, str | None, str, str | None], str | None]:
    from .extensions import fenced_code

    def highlight(code: str, attributes: str | None, language: str, lines: str | None) -> str | None:
        name: str | None = language or None
        classes: list[str] = []
        config: dict[str, Any] = {}
        if attributes:
            _, classes, config = item.handle_attrs(fenced_code.get_attrs_and_remainder(attributes)[0])
            name = classes.pop(0) if classes else None
        elif lines:
            config["hl_lines"] = fenced_code.parse_hl_lines(lines)
        if not config.get("use_pygments", True):
            return None
        options = {**item.codehilite_conf, **config}
        if classes:
            options["css_class"] = "{} {}".format(" ".join(classes), options["css_class"])
        style = options.pop("pygments_style", "default")
        return fenced_code.CodeHilite(code, lang=name, style=style, **options).hilite(shebang=False)

    return highlight
