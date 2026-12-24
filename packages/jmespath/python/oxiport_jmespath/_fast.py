"""Lets the Rust code parse and search, as long as the program has not changed how that is done."""

from __future__ import annotations

from collections import namedtuple
from types import MethodType

from oxiport_jmespath import _guard

try:
    from oxiport_jmespath import _core
except ImportError as error:
    if "subinterpreter" not in str(error):
        raise
    _core = None

TYPE_CHECKING = False
if TYPE_CHECKING:
    from typing import Any

NOT_MINE: Any = object()
_PACKAGE = __name__.rpartition(".")[0]
LONG_TEXT = 32
"""Shorter expressions are parsed faster in Python than it takes to check the library."""
MANY = 24
"""From this number of elements on, a loop with an expression for each is faster in Rust, as in `visitor.py`."""
_VERY_MANY = 200
"""The same for functions that Python already does mostly in C."""
_EACH = frozenset(("map", "sort_by", "min_by", "max_by"))


_Settings = namedtuple("_Settings", ("ordered_results", "functions", "may_use", "declined"))


class _State:
    """What is known about the library as it was made. Nothing in another interpreter."""

    searching: _guard.Guard | None = None
    calling: _guard.Guard | None = None
    parsing: _guard.Guard | None = None
    table: Any = None
    specs: Any = None
    parser: Any = None
    options: Any = None
    loads: Any = None
    attributes: Any = None
    interpreter: Any = None
    functions: Any = None
    expref: Any = None


def remember() -> None:
    """Has to be called when all modules are loaded."""
    if _core is None or not _core.is_home():
        return
    from oxiport_jmespath import ast, functions, lexer, parser, visitor

    for module in (ast, functions, lexer, parser, visitor):
        _guard.remember(module.__name__)
    _remember_searching(functions, visitor)
    modules = [f"{_PACKAGE}.lexer", f"{_PACKAGE}.parser", f"{_PACKAGE}.ast"]
    classes = [lexer.Lexer, parser.Parser, parser.ParsedResult]
    _State.parsing = _guard.Guard(modules, classes, contents=modules + classes)
    _State.parser = parser.Parser
    _State.loads = lexer.loads
    _State.attributes = vars(parser.Parser()).keys()


def _remember_searching(functions: Any, visitor: Any) -> None:
    modules = [f"{_PACKAGE}.visitor", f"{_PACKAGE}.functions"]
    classes = [visitor.Visitor, visitor.TreeInterpreter, visitor.Options, visitor._Expression]
    library = [functions.Functions, functions.FunctionRegistry]
    _State.searching = _guard.Guard(modules, classes, library, [modules[0], *classes])
    _State.calling = _guard.Guard(classes=library, contents=[modules[1], *library])
    _State.table = functions.Functions.FUNCTION_TABLE
    _State.specs = _guard.copy_of(functions.Functions.FUNCTION_TABLE)
    _State.interpreter = visitor.TreeInterpreter
    _State.functions = functions.Functions
    _State.expref = visitor._Expression


def parse(parser: Any, expression: Any) -> Any:
    """The dictionary for an expression, or nothing if Python has to parse it."""
    guard = _State.parsing
    if (
        guard is None
        or type(expression) is not str
        or type(parser) is not _State.parser
        or vars(parser).keys() != _State.attributes
        or not guard.is_unchanged()
    ):
        return None
    return _core.parse(expression, _State.loads)


def _may_use(name: str, functions: Any) -> bool:
    """Whether a function of the library still does what it did."""
    guard = _State.calling
    return (
        guard is not None
        and type(functions) is _State.functions
        and not vars(functions)
        and guard.is_unchanged()
        and _State.table.get(name) == _State.specs.get(name)
    )


def _keeps_own_methods(interpreter: Any, cache: Any) -> bool:
    """Whether the methods that an interpreter has looked up before are still its own."""
    methods = vars(_State.interpreter)
    return type(cache) is dict and all(
        type(method) is MethodType
        and method.__self__ is interpreter
        and method.__func__ is methods.get(f"visit_{kind}")
        for kind, method in list(cache.items())
    )


def _belongs_to(interpreter: Any, argument: Any) -> bool:
    """Whether an expression is evaluated by this interpreter and not by one of another search."""
    return len(vars(argument)) == 2 and argument.interpreter is interpreter


def _settings(interpreter: Any) -> Any:
    """What the Rust code needs to know about an interpreter, or nothing if Python has to do its work."""
    guard = _State.searching
    if guard is None or not guard.is_unchanged() or type(interpreter) is not _State.interpreter:
        return None
    state = vars(interpreter)
    dict_cls = state.get("_dict_cls")
    if len(state) != 4 or not _keeps_own_methods(interpreter, state.get("_method_cache")):
        return None
    ordered = False
    if dict_cls is not dict:
        from collections import OrderedDict

        if dict_cls is not OrderedDict:
            return None
        ordered = True
    return _Settings(ordered, state.get("_functions"), _may_use, NOT_MINE)


def project(interpreter: Any, each: Any, condition: Any, elements: Any) -> Any:
    """The loop of a projection over many elements, or `NOT_MINE` if Python has to do it."""
    settings = _settings(interpreter)
    return NOT_MINE if settings is None else _core.project(each, condition, elements, settings)


def flatten(interpreter: Any, elements: Any) -> Any:
    """The loop of `flatten` over many elements, or `NOT_MINE` if Python has to do it."""
    settings = _settings(interpreter)
    return NOT_MINE if settings is None else _core.flatten(elements, settings)


def call(interpreter: Any, name: Any, arguments: list[Any]) -> Any:
    """A function on a long array, or `NOT_MINE` if Python has to do it."""
    if type(name) is not str:
        return NOT_MINE
    enough = MANY if name in _EACH else _VERY_MANY
    if not any(type(argument) is list and len(argument) >= enough for argument in arguments):
        return NOT_MINE
    settings = _settings(interpreter)
    if settings is None:
        return NOT_MINE
    if not all(_belongs_to(interpreter, each) for each in arguments if type(each) is _State.expref):
        return NOT_MINE
    return _core.call(name, arguments, _State.expref, settings)
