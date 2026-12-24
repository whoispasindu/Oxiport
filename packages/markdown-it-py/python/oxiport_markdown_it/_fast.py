"""Does a whole call with the Rust code, or says that the original code has to do it."""

from __future__ import annotations

import logging
import sys
from types import MethodType
from typing import Any

from ._guard import Guard, remember

try:
    from . import _core

    if not _core.is_home():
        raise ImportError("subinterpreter")
except ImportError as error:
    if "subinterpreter" not in str(error):
        raise
    _core = None

# The modules that the Rust code repeats, and the containers in them that are not compared.
_MODULES: dict[str, tuple[str, ...]] = dict.fromkeys(
    (
        "parser_block",
        "parser_core",
        "parser_inline",
        "ruler",
        "token",
        "utils",
        "renderer",
        "_punycode",
        "common.normalize_url",
        "common.html_re",
        "common.html_blocks",
        "helpers",
        "helpers.parse_link_destination",
        "helpers.parse_link_label",
        "helpers.parse_link_title",
        *(
            f"rules_core.{name}"
            for name in (
                "state_core",
                "normalize",
                "block",
                "inline",
                "linkify",
                "replacements",
                "smartquotes",
                "text_join",
            )
        ),
        *(
            f"rules_block.{name}"
            for name in (
                "state_block",
                "blockquote",
                "code",
                "fence",
                "heading",
                "hr",
                "html_block",
                "lheading",
                "list",
                "paragraph",
                "reference",
                "table",
            )
        ),
        *(
            f"rules_inline.{name}"
            for name in (
                "state_inline",
                "autolink",
                "backticks",
                "balance_pairs",
                "emphasis",
                "escape",
                "fragments_join",
                "html_inline",
                "image",
                "link",
                "linkify",
                "newline",
                "strikethrough",
                "text",
            )
        ),
    ),
    (),
) | {
    "main": ("_PRESETS",),
    "common.utils": ("entities",),
    "common.entities": ("entities",),
    "rules_inline.entity": ("entities",),
}
_MDURL: dict[str, tuple[str, ...]] = {
    "mdurl": (),
    "mdurl._url": (),
    "mdurl._parse": (),
    "mdurl._format": (),
    "mdurl._encode": ("encode_cache",),
    "mdurl._decode": ("decode_cache",),
}

# The modules whose names other modules read.
_SHARED = ("_punycode", "common.normalize_url", "common.utils", "helpers")

# The bits of the options, as the Rust code knows them.
_FLAGS = {
    "html": 1,
    "typographer": 1 << 1,
    "xhtmlOut": 1 << 2,
    "breaks": 1 << 3,
    "store_labels": 1 << 4,
    "tasklists": 1 << 5,
    "alerts": 1 << 6,
    "tasklists_editable": 1 << 7,
    "strikethrough_single_tilde": 1 << 8,
    "inline_definitions": 1 << 9,
}
_NEEDED = ("maxNesting", "linkify", "typographer", "xhtmlOut", "breaks")
_BOOLEANS = (bool, type(None))
_CORE_LINKIFY = 1 << 3
_INLINE_LINKIFY = 1 << 1
# The block rules that write to the log.
_LOGGING = (
    "blockquote",
    "code",
    "fence",
    "heading",
    "hr",
    "html_block",
    "lheading",
    "list",
    "paragraph",
    "reference",
)


class _Chain:
    """The rules of one ruler as the library has them."""

    def __init__(self, ruler: Any) -> None:
        self.places = {id(rule.fn): (place, rule.fn, tuple(rule.alt)) for place, rule in enumerate(ruler.__rules__)}
        self.seen: dict[tuple[int, ...], tuple[int, dict[str, list[Any]]]] = {}

    def mask(self, ruler: Any) -> int | None:
        """The bits of the rules that are on, or nothing if they are not the library's own."""
        cache = ruler.__cache__
        if cache is None:
            ruler.getRules("")
            cache = ruler.__cache__
        key = tuple(map(id, cache.get("", ())))
        known = self.seen.get(key)
        if known is None:
            known = self._describe(key)
            if known is None:
                return None
            self.seen[key] = known
        return known[0] if cache == known[1] else None

    def _describe(self, key: tuple[int, ...]) -> tuple[int, dict[str, list[Any]]] | None:
        found = [self.places[each] for each in key if each in self.places]
        places = [place for place, _, _ in found]
        if len(found) != len(key) or places != sorted(set(places)):
            return None
        expected: dict[str, list[Any]] = {"": [function for _, function, _ in found]}
        for _, function, alt in found:
            for chain in alt:
                expected.setdefault(chain, []).append(function)
        return sum(1 << place for place in places), expected


class _Library:
    """What was there when the package was loaded."""

    def __init__(self) -> None:
        package = __package__
        names = {f"{package}.{name}": filled for name, filled in _MODULES.items()} | _MDURL
        for name, filled in names.items():
            remember(name, filled, whole=name.partition(".")[2] in _SHARED or name in _MDURL)
        self.guard = Guard(names)
        main = sys.modules[f"{package}.main"]
        self.markdown_it = main.MarkdownIt
        self.parsers = (main.ParserInline, main.ParserBlock, main.ParserCore)
        self.renderer = main.RendererHTML
        self.ruler = sys.modules[f"{package}.ruler"].Ruler
        self.options = sys.modules[f"{package}.utils"].OptionsDict
        self.token = sys.modules[f"{package}.token"].Token
        self.helpers, self.utils = main.helpers, main.utils
        inline, block, core = main.ParserInline(), main.ParserBlock(), main.ParserCore()
        self.terminators = inline.terminator_re
        self.chains = [_Chain(ruler) for ruler in (core.ruler, block.ruler, inline.ruler, inline.ruler2)]
        self.render_rules = {name: rule.__func__ for name, rule in main.RendererHTML().rules.items()}
        self.loggers = [logging.getLogger(f"{package}.rules_block.{name}") for name in _LOGGING]


_library: _Library | None = None


def setup() -> str:
    """Remember the library as it is now, and give the version of the port."""
    global _library
    if _core is None:
        from importlib.metadata import version

        return version("oxiport-markdown-it-py")
    _library = _Library()
    return _core.__version__


def _rules(library: _Library, md: Any) -> list[int] | None:
    """The rules that are on in the four chains, if ``md`` is put together as the library does it."""
    parser_inline, parser_block, parser_core = library.parsers
    state = md.__dict__
    inline, block, core = state.get("inline"), state.get("block"), state.get("core")
    if (
        len(state) != 8
        or state.get("helpers") is not library.helpers
        or state.get("utils") is not library.utils
        or type(inline) is not parser_inline
        or type(block) is not parser_block
        or type(core) is not parser_core
        or len(inline.__dict__) != 4
        or len(block.__dict__) != 1
        or len(core.__dict__) != 1
        or inline.__dict__.get("terminator_re") is not library.terminators
    ):
        return None
    masks = []
    for chain, ruler in zip(library.chains, (core.ruler, block.ruler, inline.ruler, inline.ruler2)):
        if type(ruler) is not library.ruler or len(ruler.__dict__) != 3:
            return None
        mask = chain.mask(ruler)
        if mask is None:
            return None
        masks.append(mask)
    return masks


def _quotes(value: Any) -> tuple[str, ...] | None:
    if type(value) not in (str, tuple, list) or len(value) < 4:
        return None
    quotes = tuple(value[:4])
    return quotes if all(type(quote) is str for quote in quotes) else None


def _flags(options: dict[str, Any]) -> int | None:
    flags = 0
    for name, bit in _FLAGS.items():
        value = options.get(name)
        if type(value) not in _BOOLEANS:
            return None
        if value:
            flags |= bit
    return flags


def _settings(library: _Library, md: Any) -> tuple[Any, ...] | None:
    """What the Rust code needs to know about ``md``."""
    masks = _rules(library, md)
    wrapper = md.__dict__.get("options")
    if masks is None or type(wrapper) is not library.options or len(wrapper.__dict__) != 1:
        return None
    options = wrapper.__dict__.get("_options")
    if type(options) is not dict or any(name not in options for name in _NEEDED):
        return None
    flags = _flags(options)
    nesting, linkify = options["maxNesting"], options["linkify"]
    if flags is None or type(linkify) not in _BOOLEANS:
        return None
    if type(nesting) is not int or not -(1 << 62) < nesting < 1 << 62:
        return None
    core, block, inline, post = masks
    if linkify and (core & _CORE_LINKIFY or inline & _INLINE_LINKIFY):
        return None
    quotes = None
    if options["typographer"]:
        quotes = _quotes(options.get("quotes"))
        if quotes is None:
            return None
    return flags, nesting, core, block, inline, post, quotes


def _ready(md: Any, src: Any, env: Any) -> tuple[_Library, tuple[Any, ...]] | None:
    library = _library
    if (
        library is None
        or type(src) is not str
        or type(env) is not dict
        or type(md) is not library.markdown_it
        or not library.guard.is_unchanged()
    ):
        return None
    for logger in library.loggers:
        if logger.isEnabledFor(logging.DEBUG):
            return None
    settings = _settings(library, md)
    return None if settings is None else (library, settings)


def _has_room(depth: int) -> bool:
    """Whether the original code would get through nesting of this depth with the stack that is left."""
    frame: Any = sys._getframe()
    used = 0
    while frame is not None:
        frame, used = frame.f_back, used + 1
    return used + depth * 6 + 50 < sys.getrecursionlimit()


def parse(md: Any, src: Any, env: Any, inline: bool) -> list[Any] | None:
    """The tokens of ``md.parse`` or ``md.parseInline``, if the Rust code can make them."""
    ready = _ready(md, src, env)
    if ready is None:
        return None
    library, settings = ready
    return _core.parse(src, env, settings, inline, _has_room, library.token)


def _is_own_renderer(library: _Library, renderer: Any) -> bool:
    if type(renderer) is not library.renderer or len(renderer.__dict__) != 1:
        return False
    rules = renderer.__dict__.get("rules")
    if type(rules) is not dict or len(rules) != len(library.render_rules):
        return False
    for name, function in library.render_rules.items():
        rule = rules.get(name)
        if type(rule) is not MethodType or rule.__func__ is not function or rule.__self__ is not renderer:
            return False
    return True


def render(md: Any, src: Any, env: Any, inline: bool) -> str | None:
    """The HTML of ``md.render`` or ``md.renderInline``, if the Rust code can make it."""
    ready = _ready(md, src, env)
    if ready is None:
        return None
    library, settings = ready
    if not _is_own_renderer(library, md.__dict__.get("renderer")):
        return None
    options = md.__dict__["options"].__dict__["_options"]
    prefix = options.get("langPrefix")
    if options.get("highlight", False) is not None or type(prefix) is not str or not prefix.isascii():
        return None
    return _core.render(src, env, settings, inline, _has_room, prefix)
