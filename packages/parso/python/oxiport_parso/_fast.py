"""Connect the original Python modules to the Rust scanner and parser."""

import re
from types import MethodType
from weakref import WeakKeyDictionary

from ._guard import is_same


class _Nothing:
    """Use Python outside the interpreter that owns the extension."""

    def __getattr__(self, name):
        return lambda *args: None


library = _Nothing()
__oxiport_version__ = "0.1.0"
_collections = {}
_grammar_fields = {"_pgen_grammar", "_parser", "_tokenizer", "_diff_parser", "_hashed", "version_info"}
_types = ()
_tables = WeakKeyDictionary()
_grammars = WeakKeyDictionary()


def register(grammar):
    """Remember which generated grammar belongs to this parser."""
    _grammars[grammar] = grammar._pgen_grammar


def remember(key, collection):
    """Keep the original contents of the mutable token sets and mappings."""
    if key is None or not library.original_scanner():
        return
    _collections[key] = collection, tuple(x.copy() if type(x) in (set, dict) else x for x in collection)


def version_key(version):
    if not _types or (type(version) is not tuple and type(version) is not PythonVersionInfo) or len(version) != 2:
        return None
    major, minor = version
    if type(major) is int and type(minor) is int:
        return major, minor
    return None


def _usable(key, collection):
    saved = _collections.get(key)
    if saved is not None and saved[0] is collection and saved[1] == collection:
        return key >= (3, 8)
    return None


def _scanner(version, collection, start, first):
    if (
        type(first) is bool
        and type(start) is tuple
        and len(start) == 2
        and (
            start is _default
            or (type(start[0]) is int and type(start[1]) is int and 0 <= start[0] < 2**60 and 0 <= start[1] < 2**60)
        )
    ):
        return _usable(version_key(version), collection)
    return None


def _prepare(grammar, recovery, symbol):
    if (
        type(grammar) is not PythonGrammar
        or type(symbol) is not str
        or symbol != "file_input"
        or type(recovery) is not bool
    ):
        return None
    if vars(grammar).keys() != _grammar_fields:
        return None
    tokenizer = grammar._tokenizer
    if (
        type(tokenizer) is not MethodType
        or tokenizer.__self__ is not grammar
        or tokenizer.__func__ is not PythonGrammar._tokenize_lines
    ):
        return None
    pgen = grammar._pgen_grammar
    if grammar._parser is not PythonParser or type(pgen) is not Grammar or _grammars.get(grammar) is not pgen:
        return None
    key = version_key(grammar.version_info)
    if key is None:
        return None
    walrus = _usable(key, _tokenize._get_token_collection(grammar.version_info))
    if walrus is None:
        return None
    compiled = _tables.get(pgen)
    if compiled is None:
        try:
            compiled = _core.Compiled(pgen, _types, PythonParser.node_map)
        except (KeyError, AttributeError, ValueError, IndexError, TypeError):
            return None
        _tables[pgen] = compiled
    return compiled, pgen, walrus


def _watch(*objects):
    for obj in objects:
        names = vars(obj)
        yield names, [k for k in names if not k.startswith("__") or k in ("__init__", "__new__", "__setattr__")]


def start():
    """Save the original names once the modules have loaded."""
    global library, __oxiport_version__, _core
    try:
        from . import _core
    except ImportError as error:
        if "subinterpreter" not in str(error):
            raise
        return
    __oxiport_version__ = _core.__version__
    if _core.is_home():
        library = _connect()


def _connect():
    global _default, _tokenize, _types, PythonVersionInfo, PythonGrammar, PythonParser, Grammar
    from . import grammar, parser, tree, utils
    from .grammar import PythonGrammar, PythonParser
    from .pgen2 import generator
    from .pgen2.generator import Grammar
    from .python import parser as driver
    from .python import token
    from .python import tokenize as _tokenize
    from .python import tree as nodes
    from .utils import PythonVersionInfo

    _default = _tokenize.tokenize_lines.__kwdefaults__["start_pos"]
    _types = tuple(token.PythonTokenTypes)
    cls = driver.Parser
    leaves = [cls._leaf_map.get(t, nodes.Operator) for t in _types]
    leaves[_types.index(driver.NAME)] = nodes.Name
    classes = [*leaves, nodes.Keyword, cls.default_node, nodes.PythonErrorNode, nodes.PythonErrorLeaf]
    watched = list(
        _watch(_tokenize, _tokenize.Token, _tokenize.PythonToken, _tokenize.FStringNode, utils.PythonVersionInfo)
    )
    watched.append((vars(re), ["match", "compile"]))
    parse = list(
        _watch(
            grammar,
            grammar.PythonGrammar,
            grammar.Grammar,
            parser,
            parser.BaseParser,
            parser.Stack,
            parser.StackNode,
            driver,
            cls,
            nodes,
            tree,
        )
    )
    parse.extend(_watch(generator.DFAState, generator.DFAPlan, generator.Grammar))
    parse.extend(_watch(*(t.value for t in _types)))
    tree_classes = (
        c for m in (nodes, tree) for c in vars(m).values() if isinstance(c, type) and c.__module__ == m.__name__
    )
    parse.extend(_watch(*tree_classes))
    parse.extend(_watch(token.PythonTokenTypes))
    parse.append((cls.node_map, list(cls.node_map)))
    parse.append((cls._leaf_map, list(cls._leaf_map)))
    return _core.Library(
        is_same,
        watched,
        parse,
        _types,
        classes,
        (_tokenize.PythonToken, _scanner, _prepare, cls, parser.StackNode, Grammar),
        [(vars(utils), ["_NON_LINE_BREAKS", "re"]), (vars(re), ["split"])],
    )
