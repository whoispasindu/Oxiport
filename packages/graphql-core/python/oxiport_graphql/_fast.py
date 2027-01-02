"""Connect the original modules to the compiled library."""

from importlib import import_module

from ._guard import is_same


class _Nothing:
    """Use the Python implementation until the library is ready."""

    def __getattr__(self, name):
        return lambda *args: None


library = _Nothing()
__oxiport_version__ = "0.1.0"


def _watch(owner, names):
    return owner, names.split()


def _methods(cls, exclude):
    return cls, [
        name
        for name, value in vars(cls).items()
        if name not in exclude
        and (name == "__init__" or not name.startswith("__"))
        and (callable(value) or isinstance(value, (property, dict)))
    ]


def _road(owners):
    tables = [vars(owner)[name] for owner, names in owners for name in names if type(vars(owner)[name]) is dict]
    return owners, tables


def _lexer(lexer, source, block):
    return [
        _methods(lexer.Lexer, {"print_code_point_at"}),
        _watch(
            lexer,
            "Token TokenKind EscapeSequence dedent_block_string_lines is_digit is_name_start _re_name_continue "
            "_KIND_FOR_PUNCT _ESCAPED_CHARS read_16_bit_hex_code read_hex_digit "
            "is_unicode_scalar_value is_supplementary_code_point",
        ),
        _watch(lexer.Token, "__init__ kind start end line column value prev next"),
        _watch(source, "Source SourceLocation"),
        _watch(source.Source, "__init__ body name location_offset"),
        _watch(block, "dedent_block_string_lines leading_white_space maxsize"),
    ]


def _parser(parser, common):
    classes = [
        name
        for name in vars(parser)
        if name.endswith("Node") and hasattr(getattr(parser, name), "__dataclass_fields__")
    ]
    owners = [
        *common,
        _methods(parser.Parser, {"parse_schema_coordinate", "unexpected"}),
        _watch(
            parser,
            "Parser Lexer Source is_source TokenKind OperationType DirectiveLocation Location "
            "MAX_NESTING_DEPTH partial cast",
        ),
        _watch(parser.OperationType, "_value2member_map_ QUERY MUTATION SUBSCRIPTION"),
        _watch(parser.DirectiveLocation, "_member_map_"),
        (parser, classes),
        _watch(parser.Location, "__init__ start end start_token end_token source"),
    ]
    for name in classes:
        cls = getattr(parser, name)
        owners.append((cls, [key for key in ("__init__", "__setattr__", "__post_init__") if key in vars(cls)]))
    return _road(owners)


def _printer(printer, block, reducer, ast):
    strings = import_module(".language.print_string", __package__)
    owners = [
        _watch(
            printer,
            "reduce render maxsize MAX_LINE_LENGTH PrintBuffer EMPTY print_doc_ast_reducer print_string "
            "print_block_string print_operation_definition print_field print_fragment_spread print_list_value "
            "print_object_value print_string_value print_arguments_definition join joined_length block wrap "
            "has_multiline_items wrapped_line_and_args",
        ),
        _watch(printer.PrintBuffer, "__init__ append indent"),
        _watch(reducer, "reduce Node ReducedNode QUERY_DOCUMENT_KEYS"),
        _watch(ast, "QUERY_DOCUMENT_KEYS"),
        _watch(block, "print_block_string _re_newline"),
        _watch(strings, "print_string escape_sequences"),
    ]
    for cls in vars(ast).values():
        if isinstance(cls, type) and issubclass(cls, ast.Node) and "kind" in vars(cls):
            owners.append((cls, ["kind"]))
    return _road(owners)


def start():
    """Save the bindings after the package has finished loading."""
    global library, __oxiport_version__
    try:
        from . import _core
    except ImportError as error:
        if "subinterpreter" not in str(error).lower():
            raise
        return
    __oxiport_version__ = _core.__version__
    if _core.is_home():
        from .language import ast, block_string, lexer, parser, printer, reducer, source

        strip = import_module(".utilities.strip_ignored_characters", __package__)
        common = _lexer(lexer, source, block_string)
        compact = _road(
            [
                *common,
                _watch(strip, "Lexer TokenKind Source is_source print_block_string is_punctuator_token_kind cast"),
                _watch(lexer, "_punctuator_token_kinds is_punctuator_token_kind"),
                _watch(block_string, "print_block_string _re_newline"),
            ]
        )
        library = _core.Library(
            ast, parser, is_same, _parser(parser, common), _printer(printer, block_string, reducer, ast), compact
        )
