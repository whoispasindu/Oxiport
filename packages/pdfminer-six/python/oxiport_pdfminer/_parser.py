"""Check parser definitions and state before reading a buffer."""

import logging
from types import MethodType

from . import _fast, settings
from ._guard import is_same

_guard = _fast.library.Guard(is_same)
_parsers = {}
_single = _fast.library.Guard(is_same)
_symbols = ()
_empty = b""
_esc = None
_expected = None
_shadows = set()
_main = None
_log = None
_cmap = None


def register(namespace, *names):
    if _guard is None:
        return
    if "PSBaseParser" in names:
        _single.watch(
            namespace,
            [
                "PSBaseParser",
                "PSStackParser",
                "log",
                "settings",
                "NONSPC",
                "END_NUMBER",
                "KWD",
                "PSKeyword",
                "END_KEYWORD",
                "PSKeywordTable",
            ],
        )
        _single.watch(
            vars(namespace["PSBaseParser"]),
            ["BUFSIZ", "nexttoken", "_add_token", "_parse_main", "_parse_number", "_parse_float", "fillbuf", "flush"],
        )
        _single.watch(vars(namespace["PSKeywordTable"]), ["dict", "klass"])
        _single.watch(vars(namespace["PSKeyword"]), [])
        _single.watch(vars(namespace["PSSymbolTable"]), [])
        _single.watch(vars(namespace["PSStackParser"]), ["push", "start_type", "end_type", "add_results", "popall"])
    if "PDFParser" in names:
        _single.watch(namespace, list(names))
        _single.watch(vars(namespace["PDFParser"]), ["do_keyword", "KEYWORD_R", "KEYWORD_ENDOBJ"])
        _single.watch(vars(namespace["PDFStreamParser"]), ["flush", "KEYWORD_OBJ", "do_keyword"])
    if "PDFContentParser" in names:
        _single.watch(namespace, list(names))
        _single.watch(
            vars(namespace["PDFContentParser"]), ["flush", "fillbuf", "do_keyword", "KEYWORD_BI", "KEYWORD_ID"]
        )
    _register_symbols(namespace, names)


def _register_symbols(namespace, names):
    global _symbols, _main, _log, _esc, _expected, _cmap
    if "PSBaseParser" in names:
        keys = (
            "PSLiteral PSKeyword PSSymbolTable PSLiteralTable PSKeywordTable LIT KWD literal_name choplist "
            "settings log ESC_STRING EOL NONSPC END_LITERAL END_NUMBER END_KEYWORD END_STRING OCT_STRING "
            "END_HEX_STRING SPC HEX_PAIR KEYWORD_ARRAY_BEGIN KEYWORD_ARRAY_END KEYWORD_PROC_BEGIN KEYWORD_PROC_END "
            "KEYWORD_DICT_BEGIN KEYWORD_DICT_END"
        )
        _guard.watch(namespace, keys.split())
        _guard.watch(vars(namespace["settings"]), ["STRICT"])
        for key in ("PSLiteralTable", "PSKeywordTable"):
            _guard.watch(vars(namespace[key]), ["dict", "klass"])
        for key in ("PSLiteral", "PSKeyword", "PSSymbolTable"):
            _guard.watch(vars(namespace[key]), [])
        _symbols = tuple(namespace[k] for k in ("LIT", "KWD", "PSLiteral", "PSKeyword"))
        _symbols += (
            namespace["PSKeywordTable"].dict,
            {namespace[k].name: namespace[k] for k in keys.split() if k.startswith("KEYWORD_")},
        )
        _esc = namespace["ESC_STRING"]
        _expected = _esc.copy()
        _main = namespace["PSBaseParser"]._parse_main
        _log = namespace["log"]
    if "CMapParser" in names:
        _cmap = namespace["CMapParser"]
        _guard.watch(vars(namespace["struct"]), ["pack"])
    _guard.watch(namespace, list(names))
    _register_classes(namespace, names)


def _register_classes(namespace, names):
    for name in names:
        cls = namespace[name]
        _guard.watch(vars(cls), [])
        keys = [
            k
            for k in vars(cls)
            if k == "BUFSIZ"
            or (name in ("PDFContentParser", "PDFParser", "PDFStreamParser") and k.startswith("KEYWORD_"))
        ]
        if keys:
            _guard.watch(vars(cls), keys)
        _shadows.update(k for k in vars(cls) if k != "_parse1")
        if name != "PSBaseParser":
            if name == "PDFContentParser":
                _parsers[cls] = (cls.KEYWORD_BI, cls.KEYWORD_ID)
            elif name == "PDFStreamParser":
                _parsers[cls] = (cls.KEYWORD_R, cls.KEYWORD_OBJ, cls.KEYWORD_ENDOBJ)
            else:
                _parsers[cls] = ()


def ready(parser, d):
    if vars(settings).get("STRICT") is not False or not _shadows.isdisjoint(d) or _log.isEnabledFor(logging.DEBUG):
        return False
    fn = d.get("_parse1")
    return (
        type(fn) is MethodType
        and fn.__func__ is _main
        and fn.__self__ is parser
        and d.get("eof") is False
        and type(d.get("_tokens")) is list
        and not d["_tokens"]
        and type(d.get("buf")) is bytes
        and type(d.get("charpos")) is int
        and 0 <= d["charpos"] < len(d["buf"]) <= 4096
        and type(d.get("bufpos")) is int
        and type(d.get("context")) is list
        and type(d.get("curstack")) is list
        and type(d.get("results")) is list
        and type(d.get("_curtoken")) is bytes
        and (d.get("curtype") is None or type(d.get("curtype")) is str)
    )


def objects(parser):
    cls = type(parser)
    if type(cls) is not type or cls not in _parsers:
        return None
    d = object.__getattribute__(parser, "__dict__")
    if d.get("buf") is _empty or not ready(parser, d):
        return None
    if _esc != _expected:
        return None
    return _fast.library.objects(parser, d, _symbols, _parsers[cls], _single, _guard)


_content = None
_methods = {}
_exec_guard = _fast.library.Guard(is_same)


def commands(namespace):
    global _content
    if _exec_guard is None:
        return
    _content = namespace["PDFContentParser"]
    cls = namespace["PDFPageInterpreter"]
    _exec_guard.watch(
        namespace,
        ["PDFPageInterpreter", "PDFContentParser", "log", "keyword_name", "PSKeyword", "LIT", "KWD", "settings"],
    )
    _exec_guard.watch(vars(cls), [])
    for key in vars(cls):
        if key.startswith("do_"):
            op = key[3:].replace("_a", "*").replace("_q", "'").replace("_w", '"')
            if op not in {"BI", "ID", "EI", "SC", "SCN", "sc", "scn", "Do"}:
                _methods[op.encode()] = key


def operations(parser, log):
    if type(parser) is not _content or _content is None or not _guard.ready() or not _exec_guard.ready():
        return None
    if (
        log.isEnabledFor(logging.DEBUG)
        or not ready(parser, vars(parser))
        or _esc != _expected
        or parser.context
        or parser.results
        or parser.curstack
    ):
        return None
    return _fast.library.operations(parser, parser.buf, parser.charpos, _methods, _symbols)


def mappings(parser, items, bf, ranges):
    if type(parser) is not _cmap or _cmap is None or not _guard.ready() or not _fast.guard.ready():
        return False
    cmap = vars(parser).get("cmap")
    if type(cmap) is not _fast.classes["FileUnicodeMap"] or "add_cid2unichr" in vars(cmap):
        return False
    table = vars(cmap).get("cid2unichr")
    return type(table) is dict and _fast.library.mappings(table, items, bf, ranges)


_xref = None
_pdf = None
_xlog = None
_xguard = _fast.library.Guard(is_same)


def cross_references(namespace):
    global _xref, _pdf, _xlog
    if _xguard is None:
        return
    _xref, _pdf, _xlog = namespace["PDFXRef"], namespace["PDFParser"], namespace["log"]
    _xguard.watch(namespace, ["PDFXRef", "PDFParser", "safe_int", "log"])
    _xguard.watch(vars(_xref), [])


def offsets(xref, parser, first, end):
    if type(xref) is not _xref or type(parser) is not _pdf or first < 0 or end >= 1 << 64:
        return None
    if not _xguard.ready() or not _guard.ready() or _xlog.isEnabledFor(logging.DEBUG):
        return None
    if not ready(parser, vars(parser)) or type(vars(xref).get("offsets")) is not dict:
        return None
    return _fast.library.offsets(xref.offsets, parser.buf, parser.charpos, first, end)
