"""What the original tests do not cover: which code does the work, odd objects, limits, and changes."""

from __future__ import annotations

import _thread
import contextlib
import copy
import gc
import pickle
import sys
import threading
import time
import tracemalloc
import typing

import pytest

from oxiport_pycparser import _fast, ast_transforms, c_ast, c_generator, c_lexer, c_parser

TEXT = """
# 1 "code.c"
typedef unsigned long size_t;
struct point { int x, y : 3; const struct point *next; } origin, *all[4];
enum color { RED = 1, GREEN, };
_Atomic(int *) shared;
static int add(const int *values, size_t count, ...) {
  int total = 0;
  for (size_t i = 0; i < count; i++) total += values[i] * (int) sizeof(int);
  switch (total) { case 1: case 2: return -1; default: break; }
#pragma omp parallel
  do { total--; } while (total > 10 && !(total & 1));
  return total ? origin.x : all[0]->next->y;
}
int old(a, b) char a; int b; { again: if (a) goto again; else ; return "a" "b"[b]; }
struct point table[] = { { 1, 2 }, [1] = { .y = 'c' }, (struct point) { 1.5f, 0x1F } };
"""


def shape(root: object) -> list[object]:
    """All attributes of all nodes, and which objects are in more than one place."""
    seen: dict[int, int] = {}
    found: list[object] = []
    todo = [root]
    while todo:
        value = todo.pop()
        if value is None or isinstance(value, (str, int)):
            found.append(value)
        elif id(value) in seen:
            found.append(("again", seen[id(value)]))
        else:
            seen[id(value)] = len(seen)
            found.append(type(value))
            if isinstance(value, list):
                found.append(len(value))
                todo.extend(value)
            else:
                names = [name for name in type(value).__slots__ if name != "__weakref__"]
                todo.extend(getattr(value, name) for name in names)
    return found


def read(text: str, filename: str = "", **options: str) -> c_ast.FileAST | None:
    """What Rust makes of a text."""
    found = _fast.library.parse(c_parser.CParser(**options), text, filename)
    return found and found[0]


def write(node: c_ast.Node, **options: bool) -> str:
    return c_generator.CGenerator(**options).visit(node)


@pytest.fixture
def python_only(monkeypatch):
    """Switches the Rust code off."""

    def switch_off():
        monkeypatch.setattr(_fast, "library", _fast._Nothing())

    return switch_off


@pytest.mark.parametrize("dialect", ["legacy", "c23"])
@pytest.mark.parametrize("text", [TEXT, "", ";", "int a;", "#pragma\n", "é;"[1:], "int f() { return ({ 1; }); }"])
def test_rust_does_the_work(text, dialect, python_only):
    made = read(text, "a.c", dialect=dialect)
    assert made is not None
    texts = [write(made), write(made, reduce_parentheses=True)]
    python_only()
    assert shape(c_parser.CParser(dialect=dialect).parse(text, "a.c")) == shape(made)
    assert [write(made), write(made, reduce_parentheses=True)] == texts


def test_new_c(python_only):
    text = (
        "auto a = nullptr; constexpr bool b = true; _BitInt(5) c = 1wb; typeof(a) d; enum E : char { A }; int e = 1'0;"
    )
    made = read(text, dialect="c23")
    assert made is not None
    assert read(text) is None
    written = write(made)
    python_only()
    assert shape(c_parser.CParser(dialect="c23").parse(text)) == shape(made)
    assert write(made) == written


def test_the_parser_is_left_as_by_the_original(python_only):
    def state():
        parser = c_parser.CParser()
        parser.parse(TEXT + '#line 7 "other.c"', "first.c")
        lexer = parser.clex
        own = {name: value for name, value in vars(lexer).items() if name != "error_func"}
        return parser._scope_stack, parser._typedef_checked_token, parser._tokens.peek(), parser._tokens.peek(2), own

    ours = state()
    python_only()
    assert state() == ours


def test_a_parser_can_be_used_again():
    parser = c_parser.CParser()
    parser.parse("typedef int T; T a;")
    with pytest.raises(c_parser.ParseError):
        parser.parse("T a;")
    assert write(parser.parse("int T;")) == "int T;\n"


def test_any_name_of_a_file():
    name = object()
    tree = c_parser.CParser().parse('int a;\n# 1 "b.c"\nint b;', name)
    assert tree.ext[0].coord.file is name
    assert tree.ext[1].coord.file == "b.c"


@pytest.mark.parametrize(
    ("text", "message"),
    [
        ("int a", "a.c: At end of input"),
        ("int a; @", "a.c:1:8: Illegal character '@'"),
        ("typedef int a; int a;", "a.c:1:20: Non-typedef 'a' previously declared as typedef in this scope"),
        ("int a = 'ab", "a.c:1:9: Unmatched '"),
        ("/* a */", "a.c:1:1: Comments are not supported, see https://github.com/eliben/pycparser#3using."),
        ("int a = 4 /*p;", "a.c:1:11: Comments are not supported, see https://github.com/eliben/pycparser#3using."),
        ("int a = 4 //p\n;", "a.c:1:11: Comments are not supported, see https://github.com/eliben/pycparser#3using."),
        ("T a;", "a.c:1:1: Invalid function definition"),
        ("int f() { return 1 }", "a.c:1:20: before: }"),
    ],
)
def test_errors_of_the_original(text, message):
    with pytest.raises(c_parser.ParseError) as caught:
        c_parser.CParser().parse(text, "a.c")
    assert str(caught.value) == message


def test_python_does_what_rust_does_not_know():
    class Text(str):
        pass

    class Parser(c_parser.CParser):
        pass

    class Lexer(c_lexer.CLexer):
        pass

    class Generator(c_generator.CGenerator):
        def visit_ID(self, node):
            return "changed"

    library = _fast.library
    changed = c_parser.CParser()
    changed.extra = 1
    for parser in (Parser(), c_parser.CParser(lexer=Lexer), changed):
        assert library.parse(parser, "int a;", "") is None
        assert write(parser.parse("int a;")) == "int a;\n"
    for text in (Text("int a;"), b"int a;", None, "\ud800", "[[a]] int b;"):
        assert library.parse(c_parser.CParser(dialect="c23"), text, "") is None
    assert write(c_parser.CParser().parse(Text("int a;"))) == "int a;\n"
    assert Generator().visit(c_parser.CParser().parse("int a = b;")) == "int a = changed;\n"


def test_nodes_of_other_kinds():
    class Own(c_ast.ID):
        pass

    class Generator(c_generator.CGenerator):
        def visit_Own(self, node):
            return "own"

    tree = c_parser.CParser().parse("int a = b;")
    tree.ext[0].init = Own("c")
    assert Generator().visit(tree) == "int a = own;\n"
    assert write(tree) == "int a = ;\n"
    tree.ext[0].init = "text"
    with pytest.raises(AttributeError):
        write(tree)


@pytest.mark.parametrize(
    ("change", "error"),
    [
        (lambda tree: setattr(tree.ext[0].type.type, "names", None), TypeError),
        (lambda tree: setattr(tree.ext[0].type, "declname", 5), TypeError),
        (lambda tree: setattr(tree, "ext", None), TypeError),
        (lambda tree: setattr(tree.ext[0], "type", "int"), AttributeError),
    ],
)
def test_errors_when_writing(change, error):
    tree = c_parser.CParser().parse("int a;")
    change(tree)
    with pytest.raises(error):
        write(tree)


def test_spaces_after_a_pointer():
    tree = c_parser.CParser().parse("int *a;")
    tree.ext[0].type.quals = [""]
    assert write(tree) == "int *  a;\n"


def test_the_level_of_a_generator():
    generator = c_generator.CGenerator()
    generator.indent_level = 4
    tree = c_parser.CParser().parse("struct S { int a; };")
    assert generator.visit(tree) == "struct S\n    {\n      int a;\n    };\n"
    assert generator.indent_level == 4
    generator.visit(c_parser.CParser().parse("int a() { }"))
    assert generator.indent_level == 0


@pytest.mark.parametrize(
    ("text", "dialect"),
    [
        ("_Alignas(" * 5000 + "int" + ")" * 5000 + " int x;", "legacy"),
        ("enum " + ": enum " * 5000 + "{A} x;", "c23"),
        ("typeof(" * 5000 + "int" + ")" * 5000 + " x;", "c23"),
        ("struct {" * 5000 + "int a;" + "} b;" * 5000, "legacy"),
        ("int f(" + "int (" * 5000 + ")" * 5000 + ");", "legacy"),
        ("int a[" + "sizeof(int[" * 5000 + "1" + "])" * 5000 + "];", "legacy"),
    ],
)
def test_types_inside_each_other(text, dialect):
    with pytest.raises(RecursionError):
        c_parser.CParser(dialect=dialect).parse(text)


def test_code_that_is_read_again_and_again():
    value = "1"
    for _ in range(11):
        value = f"(int[sizeof({value})]){{0}}[0]"
    text = f"int x = {value};"
    assert read(text) is None
    assert write(c_parser.CParser().parse(text)).startswith("int x = ((int [sizeof(")


@pytest.mark.parametrize("count", [90, 2000])
@pytest.mark.parametrize(("start", "end"), [("(", ")"), ("(int) ", ""), ("b = ", ""), ("- ", "")])
def test_many_levels(start, end, count):
    text = "int a = " + start * count + "b" + end * count + ";"
    if count == 90:
        assert write(c_parser.CParser().parse(write(c_parser.CParser().parse(text))))
    else:
        with pytest.raises(RecursionError):
            write(c_parser.CParser().parse(text))


def test_trees_that_contain_themselves():
    block = c_ast.Compound([])
    block.block_items.append(block)
    with pytest.raises(RecursionError):
        write(block)
    assert write(c_ast.Compound([])) == "{\n}\n"


def test_operators_inside_each_other():
    value = "x"
    for _ in range(61):
        value = f"a||a&&a|a^a&a==a<a<<a+a*({value})"
    with pytest.raises(RecursionError):
        c_parser.CParser().parse(f"int v = {value};")


def test_pointers_inside_each_other():
    text = "int x"
    for _ in range(12):
        text = f"int ({'*' * 95}p)({text})"
    tree = c_parser.CParser().parse(text + ";")
    with pytest.raises(RecursionError):
        write(tree)


def test_a_function_in_an_odd_place():
    text = "void f(void) { int q; } void g(void) { struct { int a; } x, y; a = ({ b; }); }"
    first, second = c_parser.CParser().parse(text).ext
    second.body.block_items.insert(0, first)
    assert "\n  struct \n" in write(c_ast.FileAST([second]))
    del second.body.block_items[0]
    value = second.body.block_items[-1]
    value.lvalue, value.rvalue = c_ast.Compound([c_ast.ID("l")]), c_ast.Compound([first])
    assert "({\nl;\n}\n) = (" in write(second.body)


def test_a_pointer_to_itself():
    pointer = c_ast.PtrDecl([], None)
    pointer.type = pointer
    tree = c_ast.FileAST([c_ast.Decl("x", [], [], [], [], pointer, None, None)])
    timer = threading.Timer(0.3, _thread.interrupt_main)
    timer.start()
    with pytest.raises(KeyboardInterrupt):
        write(tree)
    timer.join()


def test_ctrl_c_in_odd_objects():
    class Word(str):
        calls = 0

        def __eq__(self, other):
            Word.calls += 1
            if Word.calls == 1:
                raise KeyboardInterrupt
            return str.__eq__(self, other)

        __hash__ = str.__hash__

    class Level:
        def __index__(self):
            raise KeyboardInterrupt

        def __bool__(self):
            raise KeyboardInterrupt

    tree = c_parser.CParser().parse("const struct S { int a; } b, c;")
    tree.ext[0].quals, tree.ext[1].quals = [Word("const")], [Word("const")]
    with pytest.raises(KeyboardInterrupt):
        write(tree)
    assert Word.calls == 1
    assert write(c_parser.CParser().parse("int a;"), reduce_parentheses=Level()) == "int a;\n"


def test_a_very_large_level():
    generator = c_generator.CGenerator()
    generator.indent_level = 10**30
    with pytest.raises((MemoryError, OverflowError)):
        generator.visit(c_ast.Compound([]))


def changed_visit(self, node):
    return "changed"


@pytest.mark.parametrize(
    ("owner", "name", "value"),
    [
        (c_parser.CParser, "_parse_expression", changed_visit),
        (c_parser.CParser, "extra", changed_visit),
        (c_parser, "Coord", tuple),
        (c_parser, "len", len),
        (c_lexer.CLexer, "token", changed_visit),
        (c_lexer, "Token", tuple),
        (ast_transforms, "fix_switch_cases", changed_visit),
        (c_ast, "TypeDecl", tuple),
        (c_ast.TypeDecl, "__init__", changed_visit),
        (c_ast.TypeDecl, "__setattr__", changed_visit),
        (c_ast.Node, "__init__", changed_visit),
    ],
)
def test_changed_names_when_reading(monkeypatch, owner, name, value):
    assert read("int a;") is not None
    monkeypatch.setattr(owner, name, value, raising=False)
    assert read("int a;") is None
    monkeypatch.undo()
    assert read("int a;") is not None


@pytest.mark.parametrize(
    ("owner", "name", "value"),
    [
        (c_generator.CGenerator, "visit_ID", changed_visit),
        (c_generator, "len", len),
        (c_ast, "ID", tuple),
    ],
)
def test_changed_names_when_writing(monkeypatch, owner, name, value):
    tree = c_parser.CParser().parse("int a = b;")
    monkeypatch.setattr(owner, name, value, raising=False)
    expected = "changed" if name == "visit_ID" else "b"
    assert write(tree) == f"int a = {expected};\n"
    monkeypatch.undo()
    assert write(tree) == "int a = b;\n"


def test_changed_contents(monkeypatch):
    monkeypatch.setitem(c_lexer._keyword_map, "integer", "INT")
    assert write(c_parser.CParser().parse("integer a;")) == "integer a;\n"
    monkeypatch.undo()
    with pytest.raises(c_parser.ParseError):
        c_parser.CParser().parse("integer a;")
    monkeypatch.setitem(c_generator.CGenerator.precedence_map, "+", 11)
    tree = c_parser.CParser().parse("int a = (b + c) * d;")
    assert write(tree, reduce_parentheses=True) == "int a = b + c * d;\n"
    monkeypatch.undo()
    assert write(tree, reduce_parentheses=True) == "int a = (b + c) * d;\n"


def test_a_changed_lexer():
    parser = c_parser.CParser()
    parser.clex._keyword_map["integer"] = "INT"
    assert parser.parse("integer a;").ext[0].type.type.names == ["integer"]


def test_python_adds_names_by_itself():
    tree = c_parser.CParser().parse(TEXT)
    for made in (copy.deepcopy(tree), pickle.loads(pickle.dumps(tree, 2))):
        assert write(made) == write(tree)
    assert read(TEXT) is not None


def test_memory_is_given_back():
    def work():
        for _ in range(20):
            write(c_parser.CParser().parse(TEXT))
            c_parser.CParser(dialect="c23").parse("[[a]] int b;")
        gc.collect()

    work()
    tracemalloc.start()
    try:
        work()
        before = tracemalloc.get_traced_memory()[0]
        work()
        assert tracemalloc.get_traced_memory()[0] - before < 20_000
    finally:
        tracemalloc.stop()


def test_threads():
    text = "".join(f"int a{at}(int b) {{ return b + {at}; }}\n" for at in range(500))
    expected = shape(c_parser.CParser().parse(text))
    found = []
    threads = [
        threading.Thread(target=lambda: found.append(shape(c_parser.CParser().parse(text)) == expected))
        for _ in range(4)
    ]
    for thread in threads:
        thread.start()
    for thread in threads:
        thread.join()
    assert found == [True] * 4


@pytest.mark.parametrize("name", ["read", "write"])
def test_ctrl_c_stops_long_work(name):
    text = "".join(f"int a{at}(int b) {{ return b + {at}; }}\n" for at in range(8000))
    tree = c_parser.CParser().parse(text)
    job = {"read": lambda: c_parser.CParser().parse(text), "write": lambda: write(tree)}[name]
    start = time.perf_counter()
    job()
    whole = time.perf_counter() - start
    timer = threading.Timer(whole / 5, _thread.interrupt_main)
    with pytest.raises(KeyboardInterrupt):
        timer.start()
        for _ in range(50):
            job()
    timer.join()
    assert write(c_parser.CParser().parse("int a;")) == "int a;\n"


def look_at_types() -> None:
    """Read hints and docstrings as tools do, for which Python adds names to modules and classes."""
    for name, module in list(sys.modules.items()):
        if name.partition(".")[0] == "oxiport_pycparser":
            for value in (module, *vars(module).values()):
                if value is module or isinstance(value, type):
                    with contextlib.suppress(Exception):
                        typing.get_type_hints(value)
                    getattr(value, "__doc__", None)


def test_looking_at_types_is_no_change():
    look_at_types()
    assert read(TEXT) is not None
