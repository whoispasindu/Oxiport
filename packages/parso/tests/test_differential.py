"""Compare syntax trees, stream state, exceptions and token boundaries."""

from __future__ import annotations

import random
from pathlib import Path
from types import ModuleType

import pytest

import oxiport_parso as port


def kind(obj):
    cls = type(obj)
    return cls.__module__.removeprefix("oxiport_"), cls.__qualname__


def shape(root):
    """Include slots, child order and parent links. Keep the graph alive throughout."""
    rows = []
    pending = [(root, None)]
    seen = {}
    while pending:
        node, parent = pending.pop()
        assert node.parent is parent
        assert id(node) not in seen
        seen[id(node)] = len(rows)
        attributes = []
        for cls in type(node).__mro__:
            for name in getattr(cls, "__slots__", ()):
                if name not in ("children", "parent", "__weakref__") and hasattr(node, name):
                    value = getattr(node, name)
                    attributes.append((name, kind(value), getattr(value, "name", value)))
        if hasattr(node, "__dict__"):
            attributes.append(tuple(vars(node).items()))
        children = getattr(node, "children", ())
        if children:
            assert type(children) is list
            assert id(children) not in seen
            seen[id(children)] = len(rows)
        rows.append((kind(node), node.type, seen.get(id(parent)), kind(children), len(children), attributes))
        pending.extend((child, node) for child in reversed(children))
    return rows


def failure(exc):
    if exc is None:
        return None
    leaf = shape(exc.error_leaf) if hasattr(exc, "error_leaf") else None
    return kind(exc), str(exc), leaf, failure(exc.__cause__), failure(exc.__context__), exc.__suppress_context__


def parse_result(lib, code, version, strict=False, errors=False):
    grammar = lib.load_grammar(version=version)
    try:
        root = grammar.parse(code, error_recovery=not strict)
    except Exception as exc:
        return failure(exc)
    result = [shape(root), root.get_code(), root.get_code(False)]
    if errors:
        try:
            result.append([(kind(i), list(vars(i).items())) for i in grammar.iter_errors(root)])
        except Exception as exc:
            result.append(failure(exc))
    leaf = root.get_first_leaf()
    positions = []
    while leaf is not None:
        following = leaf.get_next_leaf()
        if following is not None:
            assert following.get_previous_leaf() is leaf
        else:
            assert root.get_last_leaf() is leaf
        positions.append((leaf.start_pos, leaf.end_pos))
        leaf = following
    result.append(positions)
    return result


def trace(lib, lines, version, start, initial, first):
    lexer = lib.python.tokenize
    indents = initial.copy()
    tokens = lexer.tokenize_lines(lines, version_info=version, indents=indents, start_pos=start, is_first_token=first)
    result = []
    try:
        for token in tokens:
            assert token.type is getattr(lexer, token.type.name)
            result.append((kind(token), token.type.name, *token[1:], indents.copy()))
    except Exception as exc:
        result.append(failure(exc))
    return result, indents, lines


def mutate(code, rng):
    pos = rng.randrange(len(code) + 1)
    lines = code.splitlines(keepends=True) or [""]
    index = rng.randrange(len(lines))
    mode = rng.randrange(5)
    if mode == 0:
        return code[:pos]
    if mode == 1:
        del lines[index]
    elif mode == 2:
        lines[index] = rng.choice(["\f", "\t", "", "   "]) + lines[index].lstrip()
    elif mode == 3:
        return code[:pos] + rng.choice(["🚲", ":", "'", 'f"{', "\r", "σ", "\0", "\\\r\n"]) + code[pos + 1 :]
    else:
        return code.replace("\n", rng.choice(["\r", "\r\n", "\v", "\n\n"]))
    return "".join(lines)


@pytest.mark.parametrize("minor", range(6, 15))
def test_versions(original: ModuleType, minor: int):
    version = f"3.{minor}"
    rng = random.Random(minor)
    source = 'class A:\n    def f(self, α=0x_F):\n        return f"{α!r:{2}}", (x := α)\n'
    for code in [source, "", *(mutate(source, rng) for _ in range(18))]:
        for strict in (False, True):
            expected = parse_result(original, code, version, strict, True)
            assert parse_result(port, code, version, strict, True) == expected
        lines = port.split_lines(code, keepends=True)
        args = ((3, minor), (10, 3), [0, 2], True)
        assert trace(original, lines.copy(), *args) == trace(port, lines.copy(), *args)


def test_diff_cache(original: ModuleType, tmp_path: Path):
    path = tmp_path / "editing.py"
    prior = {}
    for expr in ["lambda a: a", "a +", "a + 3", "f'{2}'", "f'{2}'"]:
        code = f"class C:\n    x = {expr}\n    y = 1\n"
        trees = []
        for lib in (port, original):
            tree = lib.parse(code, path=path, diff_cache=True)
            assert prior.setdefault(lib, tree) is tree
            trees.append(shape(tree))
        assert trees[0] == trees[1]


def test_stream(original: ModuleType):
    def consume(lib):
        grammar = lib.load_grammar()
        parser = lib.python.parser.Parser(grammar._pgen_grammar)
        states = []

        def stream():
            for token in grammar._tokenize("  x =\n  y + 1\nz"):
                states.append([(s.nonterminal, s.dfa.is_final, [shape(n) for n in s.nodes]) for s in parser.stack])
                yield token

        root = parser.parse(stream())
        assert root.children is parser.stack[0].nodes
        return states, shape(root), parser.syntax_errors, parser._indent_counter, parser._omit_dedent_list

    assert consume(port) == consume(original)
