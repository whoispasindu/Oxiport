"""Compares the port with the original on random C programs and on trees that a program has changed."""

from __future__ import annotations

import copy
import importlib
import random
from collections.abc import Callable
from types import ModuleType
from typing import Any

import pytest

import oxiport_pycparser as port
from oxiport_pycparser import _fast


def words(text: str) -> list[str]:
    return text.split()


NAMES = words("a b c x T U S foo")
TYPES = """
int
char
unsigned
long long
unsigned long int
double
void
_Bool
T
U
struct S
union U
enum E
struct {int a;}
struct S {int a, *b; T c:3; int :0;}
struct {struct {int q;}; union {int z;} w;}
enum {A, B=2, C,}
enum E : int {Q}
_Atomic(int)
_Atomic(int*)
_Atomic int
_BitInt(5)
unsigned _BitInt(3)
bool
typeof(x)
typeof(int*)
""".strip().splitlines()
WORDS = words("const volatile static extern typedef auto inline _Noreturn _Alignas(8) constexpr _Atomic")
OPERATORS = words("+ - * / % << >> < > <= >= == != & | ^ && || = += <<= ,")
VALUES = words(r"""
0 42 0x1F 0b101 017 1u 2UL 3ll 4ULL 1.5 2e3 .5f 1.5L 0x1.8p3 'a' '\n' L'x' u8'a' 'ab' "s" L"w" "\x1" "" true nullptr
1wb 2uwb 1.5dd 1'000 '\x41'
""")
ENDS = ["", "3", "a+1", "static 5", "const", "*", "static const 4", "const *"]
PARTS = [*NAMES, *WORDS, *OPERATORS, *VALUES]
PARTS += words("( ) { } [ ] ; : ? . -> ... # @ $ \\ ' \" /* // [[a]] case default sizeof 0x 1e é")
PARTS += ["\n", "\r", "\f", "\0", "\n#pragma x\n", '\n# 1 "f" 2\n', "\n#line 7\n"]
STARTS = ["", "typedef int T;\n", "typedef int T, U; struct S;\n"]


class Programs:
    """Makes random programs."""

    def __init__(self, seed: int) -> None:
        self.random = random.Random(seed)
        self.pick = self.random.choice

    def value(self, depth: int = 0) -> str:
        if depth > 3 or self.random.random() < 0.35:
            return self.pick(NAMES + VALUES)
        one, two, name = self.value(depth + 1), self.value(depth + 1), self.pick(NAMES)
        kind = self.type()
        return self.pick(
            [f"{one} {self.pick(OPERATORS)} {two}"] * 6
            + [f"({one})", f"{one} ? {two} : {name}", f"{self.pick('-+!~*&')}{one}", f"--{one}", f"{one}++"]
            + [f"{one}[{two}]", f"{one}({two}, {name})", f"{one}()", f"{one}.{name}", f"{one}->{name}"]
            + [f"({kind}) {one}", f"sizeof({kind})", f"sizeof {one}", f"({kind}) {{{one}, .{name} = {two}}}"]
            + [f"_Alignof({kind})", f"offsetof({kind}, a.b[1])", f"__builtin_va_arg({one}, {kind})", '"a" "b"']
            + [f"_Generic({one}, {kind}: {two}, default: {name})", f"({{ {one}; {name}: {two}; }})"]
        )

    def type(self) -> str:
        return f"{self.pick(['', '', 'const '])}{self.pick(TYPES)} {self.name('', 2)}"

    def name(self, name: str, depth: int = 0) -> str:
        if depth > 3 or self.random.random() < 0.4:
            return name
        inner = self.name(name, depth + 1)
        words = self.pick(["", "const ", "volatile const ", "_Atomic "])
        some = self.pick(["", "void", "a, b", "int T, T x", f"{self.pick(TYPES)} {self.name('a', 2)}, ..."])
        return self.pick([f"*{words}{inner}"] * 3 + [f"{inner}[{self.pick(ENDS)}]", f"{inner}({some})", f"({inner})"])

    def declaration(self) -> str:
        words = " ".join(self.pick(WORDS) for _ in range(self.pick([0, 0, 1, 2])))
        kind, one, two = self.pick(TYPES), self.name(self.pick(NAMES)), self.name(self.pick(NAMES))
        value = self.value(2)
        return self.pick(
            [f"{words} {kind} {one};", f"{words} {kind} {one}, {two};", f"{kind} {one} = {value}, {two};"] * 3
            + [f"typedef {kind} {one};", f"{kind} {one} = {{{value}, [1] = {{{value}}}, .a.b = 1,}};", f"{kind};"]
            + [f'_Static_assert({value}, "m");', "#pragma foo bar\n", '_Pragma("x")', f"auto a = {value};"]
        )

    def statement(self, depth: int = 0) -> str:
        if depth > 2:
            return self.pick([";", "a = 1;", "int b;"])
        value, one, two = self.value(1), self.statement(depth + 1), self.statement(depth + 1)
        return self.pick(
            [f"{value};", f"{{{one} {two}}}", f"if ({value}) {one}", f"if ({value}) {one} else {two}"]
            + [self.declaration(), f"while ({value}) {one}", f"do {one} while ({value});", f"return {value};"]
            + [f"for ({self.declaration()} {value}; {value}) {one}", f"for (;;) {one}", "break;", "goto a;", "return;"]
            + [f"switch ({value}) {{ case 1: case 2: {one} {two} default: {one} }}", f"a: {one}", "b:"]
            + [f"#pragma once\n{one}", f'\n#line 5 "f.c"\n{one}', f'\n# 9 "g.h" 1 2\n{one}']
        )

    def part(self) -> str:
        words, kind = self.pick(["", "static "]), self.pick([*TYPES, ""])
        old = self.pick(["", "", "int a; char b;"])
        body = f"{{ {self.statement()} {self.statement()} }}"
        function = f"{words}{kind} {self.name('foo(a, b)', 3)} {old} {body}"
        return self.pick([self.declaration(), self.declaration(), function])

    def damaged(self, text: str) -> str:
        if self.random.random() < 0.3:
            return "".join(character for character in text if character != " " or self.random.random() < 0.5)
        at = self.random.randrange(len(text) + 1)
        if self.random.random() < 0.5:
            return text[:at] + self.pick(PARTS) + text[at:]
        return text[:at] + text[at + self.random.randrange(1, 5) :]


def shape(root: Any) -> list[Any]:
    """All attributes of all nodes, and which objects are in more than one place."""
    seen: dict[int, int] = {}
    found: list[Any] = []
    todo = [root]
    while todo:
        value = todo.pop()
        if value is None or isinstance(value, (str, int)):
            found.append((type(value), value))
        elif id(value) in seen:
            found.append(("again", seen[id(value)]))
        else:
            seen[id(value)] = len(seen)
            found.append((type(value).__name__, len(value) if isinstance(value, list) else 0))
            names = [name for name in getattr(type(value), "__slots__", ()) if name != "__weakref__"]
            todo.extend(value if isinstance(value, list) else [getattr(value, name) for name in names])
    return found


def outcome(work: Callable[[], Any]) -> tuple[Any, ...]:
    try:
        return "ok", work()
    except Exception as error:
        return "error", type(error).__name__, str(error)


def pairs(one: Any, other: Any) -> list[tuple[Any, Any]]:
    """All nodes of two equal trees."""
    found = [(one, other)]
    for first, second in found:
        found.extend((a[1], b[1]) for a, b in zip(first.children(), second.children(), strict=True))
    return found


def change(chance: random.Random, one: Any, other: Any) -> None:
    """Changes two equal trees in the same way."""
    nodes = pairs(one, other)
    for first, second in chance.choices(nodes, k=2):
        names = [name for name in first.__slots__ if name not in ("coord", "__weakref__")]
        if not names:
            continue
        name = chance.choice(names)
        own = getattr(first, name)
        if isinstance(own, list) and own and chance.random() < 0.5:
            at = chance.randrange(len(own))
            del own[at], getattr(second, name)[at]
            continue
        value = chance.choice([None, "", "x", "+", "sizeof", 0, 5, "node", "node", "list"])
        for node, tree in zip((first, second), copy.deepcopy(chance.choice(nodes)), strict=True):
            setattr(node, name, {"node": tree, "list": []}.get(value, value) if isinstance(value, str) else value)


def writers(library: ModuleType, tree: Any) -> list[tuple[Any, ...]]:
    generator = importlib.import_module(f"{library.__name__}.c_generator").CGenerator
    found = []
    for is_short in (False, True):
        made = generator(is_short)
        made.indent_level = 2
        text = outcome(lambda made=made: made.visit(tree))
        found.append((*text, made.indent_level))
    return found


@pytest.mark.parametrize("dialect", ["legacy", "c23"])
@pytest.mark.parametrize("seed", range(4))
def test_random_programs(original: ModuleType, seed: int, dialect: str):
    programs = Programs(seed)
    count = read = 0
    while count < 250:
        text = programs.pick(STARTS) + "\n".join(programs.part() for _ in range(programs.pick([1, 1, 2])))
        if programs.random.random() < 0.2:
            text = programs.damaged(text)
        first = outcome(lambda text=text: original.CParser(dialect=dialect).parse(text, "a.c"))
        second = outcome(lambda text=text: port.CParser(dialect=dialect).parse(text, "a.c"))
        count += 1
        if first[0] == "error" or second[0] == "error":
            assert first == second, text
            continue
        assert shape(first[1]) == shape(second[1]), text
        read += _fast.library.parse(port.CParser(dialect=dialect), text, "a.c") is not None
        assert writers(original, first[1]) == writers(port, second[1]), text
        change(programs.random, first[1], second[1])
        assert writers(original, first[1]) == writers(port, second[1]), text
    assert read > 25
