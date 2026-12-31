"""Check the native results and the handoff to Python."""

import pickle
from pathlib import Path

import pytest

import oxiport_graphql as port
from oxiport_graphql import _fast
from oxiport_graphql.language import Source, TokenKind, ast, lexer, parser, printer


def native(source, kind="document", no_location=False, total=None, fragments=False, empty=True, limits=(None,) * 3):
    return _fast.library.parse(kind, source, no_location, total, fragments, empty, *limits)


def test_document_and_tokens():
    assert port.__version__ == "3.3.3"
    assert port.__oxiport_version__ == "0.1.0"
    source = Source("#😀\r\n{hero} #end", "example", (3, 5))
    doc = native(source)
    assert list(vars(doc)) == ["loc", "definitions", "token_count"]
    assert doc.token_count == 5
    assert doc.loc.source is source
    assert (doc.loc.start, doc.loc.end) == (0, 15)
    (operation,) = doc.definitions
    assert operation.operation is ast.OperationType.QUERY
    assert list(vars(operation)) == [
        "loc",
        "selection_set",
        "description",
        "name",
        "variable_definitions",
        "directives",
        "operation",
    ]
    assert operation.directives is operation.variable_definitions is None
    assert operation.loc is not operation.selection_set.loc
    assert operation.loc.start_token is operation.selection_set.loc.start_token
    (field,) = operation.selection_set.selections
    assert list(vars(field)) == ["loc", "directives", "name", "alias", "arguments", "selection_set"]
    assert field.alias is field.arguments is field.directives is field.selection_set is None
    assert field.name.value is field.loc.start_token.value
    assert field.loc.start_token is field.name.loc.end_token
    token = doc.loc.start_token
    prev = None
    chain = []
    while token:
        assert token.prev is prev
        chain.append((token.kind, token.start, token.end, token.line, token.column, token.value))
        prev, token = token, token.next
    assert prev is doc.loc.end_token
    assert chain == [
        (TokenKind.SOF, 0, 0, 0, 0, None),
        (TokenKind.COMMENT, 0, 2, 1, 1, "😀"),
        (TokenKind.BRACE_L, 4, 5, 2, 1, None),
        (TokenKind.NAME, 5, 9, 2, 2, "hero"),
        (TokenKind.BRACE_R, 9, 10, 2, 6, None),
        (TokenKind.COMMENT, 11, 15, 2, 8, "end"),
        (TokenKind.EOF, 15, 15, 2, 12, None),
    ]
    assert pickle.loads(pickle.dumps(doc)) == doc


def test_shared_token_values():
    name = native("GraphQL", "type").name
    assert name.value == "GraphQL"
    assert name.value is name.loc.start_token.value


def test_options():
    source = "#😀\n{}"
    doc = native(source, no_location=True, total=3, limits=(2, 1, 5))
    assert doc.loc is doc.definitions[0].selection_set.loc is None
    assert doc.token_count == 3
    assert native(source, empty=False) is None
    assert native(source, total=2) is None
    for limits in [(1, None, None), (2, 0, 5), (2, 1, 4)]:
        assert native(source, limits=limits) is None
    for limit in [True, 3.0, -1, 2**100]:
        assert native(source, total=limit) is None
    assert native(source, no_location=1) is None
    assert native(source, fragments=1) is None


def test_const_nodes_and_escapes():
    obj = native(r'{a: ["\uD83D\uDE00\u{000000000041}", null, -2.0e+3]}', "const_value")
    assert type(obj) is ast.ObjectValueNode
    (field,) = obj.fields
    assert type(field) is ast.ObjectFieldNode
    assert type(field.value) is ast.ListValueNode
    assert field.value.values[0].value == "😀A"
    assert _fast.library.print_ast(obj, None) == '{ a: ["😀A", null, -2.0e+3] }'
    assert native("[$x]", "const_value") is None
    assert _fast.library.print_ast(native("[$x]", "value"), None) == "[$x]"
    assert _fast.library.print_ast(native("[Float!]!", "type"), None) == "[Float!]!"
    assert _fast.library.print_ast(ast.StringValueNode(value='\x00\n"\x9f'), None) == r'"\u0000\n\"\u009F"'


def test_block_strings_and_strip():
    source = '{ f(x: """\r\n  hello\r    world\n  """) #comment\n ...F }'
    doc = native(source)
    assert _fast.library.print_ast(doc, 0) == '{ f(x: """\nhello\n  world\n""") ...F }'
    assert _fast.library.strip_ignored_characters(Source(source)) == '{f(x:"""\nhello\n  world""")...F}'
    assert _fast.library.strip_ignored_characters('\ufeff a, b #x\n ...c "\\u0041"') == 'a b ...c "\\u0041"'
    assert _fast.library.strip_ignored_characters("#only") == ""


def test_fragment_arguments():
    source = "fragment F($x: Int = 1) on T { ...G(x: $x) }"
    assert native(source) is None
    doc = native(source, fragments=True)
    assert _fast.library.print_ast(doc, None) == "fragment F($x: Int = 1) on T {\n  ...G(x: $x)\n}"
    assert native("fragment F on T {}").definitions[0].variable_definitions == ()
    assert native("fragment F on T {}", fragments=True).definitions[0].variable_definitions is None


def test_schema_and_coordinates():
    doc = native('directive @d @x repeatable on | FIELD | OBJECT type T implements & I & J { "id" id: ID! }')
    assert _fast.library.print_ast(doc, None) == (
        'directive @d @x repeatable on FIELD | OBJECT\n\ntype T implements I & J {\n  "id"\n  id: ID!\n}'
    )
    assert type(doc.definitions[0].directives[0]) is ast.DirectiveNode
    for coordinate in ["T", "T.f", "T.f(x:)", "@d", "@d(x:)"]:
        assert _fast.library.print_ast(port.parse_schema_coordinate(coordinate), None) == coordinate


@pytest.mark.parametrize("source", ["{", "{a(x: 01)}", "extend type T", "enum E {null}", "directive @d on BAD"])
def test_errors(source):
    assert native(source) is None
    with pytest.raises(port.GraphQLSyntaxError) as failure:
        port.parse(source)
    assert failure.value.__context__ is None


def test_unusual_input():
    class Text(str):
        pass

    class CustomSource(Source):
        pass

    for source in [Text("{}"), CustomSource("{}"), Source(Text("{}")), "\ud800", '"\\uD800"']:
        assert native(source) is None
        assert _fast.library.strip_ignored_characters(source) is None
    assert native("[" * 101 + "]" * 101, "value") is None
    assert _fast.library.print_ast(ast.NameNode(value=Text("name")), None) is None
    assert _fast.library.print_ast(ast.NameNode(value="\udfff"), None) is None
    assert _fast.library.print_ast(ast.NameNode(value="a"), False) is None
    assert _fast.library.print_ast(ast.FieldNode(name=[]), None) is None
    assert _fast.library.print_ast(ast.ListValueNode(values=[ast.IntValueNode(value="2")]), 0) == "[2]"


def test_replaced_parser(monkeypatch):
    monkeypatch.setattr(parser.Parser, "parse_document", lambda self: "called")
    assert native("{}") is None
    assert port.parse("{}") == "called"
    assert _fast.library.strip_ignored_characters("{ a }") == "{a}"


def test_replaced_lexer(monkeypatch):
    monkeypatch.setattr(lexer.Lexer, "read_name", None)
    assert native("{a}") is None
    assert _fast.library.strip_ignored_characters("{a}") is None


def test_replaced_reducer(monkeypatch):
    node = ast.NameNode(value="x")
    monkeypatch.setitem(printer.print_doc_ast_reducer, "name", lambda _: printer.PrintBuffer("y"))
    assert _fast.library.print_ast(node, None) is None
    assert port.print_ast(node) == "y"
    assert native("{x}") is not None


def test_large_schema():
    path = Path(__file__).parent / "upstream" / "fixtures" / "github_schema.graphql"
    doc = native(path.read_text(encoding="utf-8"), no_location=True)
    assert doc is not None
    assert _fast.library.print_ast(doc, None) is not None
