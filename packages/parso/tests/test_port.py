"""Tests that do not need parso installed."""

from __future__ import annotations

import builtins
import contextlib
import copy
import importlib
import inspect
import pickle
import pkgutil
import sys
import typing
from pathlib import Path

import pytest

import oxiport_parso as port
from oxiport_parso import _fast, cache
from oxiport_parso.python import tokenize, tree
from oxiport_parso.python.parser import Parser


def rust(source="v = 42", grammar=None, recover=True):
    return _fast.library.parse(grammar or port.load_grammar(), port.split_lines(source, True), recover, "file_input")


def test_metadata():
    assert port.__version__ == "0.8.8"
    assert port.__oxiport_version__ == "0.1.0"
    assert cache._VERSION_TAG.startswith("oxiport-")


def inspect_definitions(module):
    objects = list(vars(module).values())
    for value in objects.copy():
        if inspect.isclass(value) and value.__module__ == module.__name__:
            objects.extend(vars(value).values())
    for obj in objects:
        if inspect.isclass(obj) or inspect.isfunction(obj):
            getattr(obj, "__doc__", None)
            with contextlib.suppress(NameError, TypeError, AttributeError):
                typing.get_type_hints(obj)


def test_rust_stays_active(monkeypatch):
    monkeypatch.setattr(builtins, "_", "prompt", raising=False)
    for name in ("fractions", "mailbox", "html.parser"):
        importlib.import_module(name)
    for module in pkgutil.walk_packages(port.__path__, port.__name__ + "."):
        inspect_definitions(importlib.import_module(module.name))
    inspect_definitions(port)
    inputs = ["", "a +", "x = 0b0001\n", "   x\n y\n", "f'{x:{2}}'", "αβ = 😺\r", "x='''\r\n", "def f(x):\n    pass"]
    answers = []
    for minor in range(6, 15):
        grammar = port.load_grammar(version=f"3.{minor}")
        for source in inputs:
            root = rust(source, grammar)
            assert root is not None and root.get_code() == source
            answers.append(root)
        version = grammar.version_info
        collection = tokenize._get_token_collection(version)
        assert _fast.library.tokenize(version, collection, (1, 0), True) == (minor >= 8)
    assert len(answers) == 72


def test_errors_and_surrogates():
    assert rust("1+", recover=False) is None
    with pytest.raises(port.ParserSyntaxError) as info:
        port.parse("1+", error_recovery=False)
    assert info.value.message == "SyntaxError: invalid syntax"
    assert rust("\udfff") is None
    assert port.parse("\udfff").get_code() == "\udfff"


def test_mutated_classes(monkeypatch):
    monkeypatch.setattr(tree.Name, "__init__", lambda *a: None)
    assert rust() is None


def test_replaced_method(monkeypatch):
    original = Parser.convert_leaf

    def patched(self, typ, value, prefix, start):
        return original(self, typ, value, "!" + prefix, start)

    monkeypatch.setattr(Parser, "convert_leaf", patched)
    assert rust() is None
    assert port.parse("x").get_code() == "!x!"


def test_replaced_parser_map(monkeypatch):
    monkeypatch.setitem(Parser._leaf_map, tokenize.NUMBER, tree.String)
    assert rust() is None
    assert type(port.parse("1").get_first_leaf()) is tree.String


def test_replaced_tokenizer(monkeypatch):
    grammar = port.load_grammar()
    monkeypatch.setattr(grammar, "_tokenizer", lambda lines: grammar._tokenize("different"))
    assert rust() is None
    assert grammar.parse("a").get_code() == "different"


def test_changed_collection(monkeypatch):
    grammar = port.load_grammar()
    assert rust() is not None
    collection = tokenize._get_token_collection(grammar.version_info)
    monkeypatch.delitem(collection.fstring_pattern_map, "f'")
    assert rust() is None
    assert next(grammar._tokenize("f'a'")).type is tokenize.OP


def test_tables(monkeypatch):
    grammar = port.load_grammar()
    assert rust() is not None
    generated = grammar._pgen_grammar
    dfa = generated.nonterminal_to_dfas["file_input"][0]
    with monkeypatch.context() as changes:
        changes.setattr(dfa, "transitions", dfa.transitions.copy())
        assert rust() is None
    monkeypatch.setattr(generated, "reserved_syntax_strings", {})
    assert rust() is None


def test_stream_and_indent_timing():
    seen = []
    indents = [0]

    def lines():
        seen.append(1)
        yield "  a\n"
        seen.append(2)
        yield "b"

    tokens = tokenize.tokenize_lines(lines(), version_info=(3, 9), indents=indents)
    assert not seen
    assert next(tokens).type is tokenize.INDENT
    assert indents == [0]
    assert next(tokens).string == "a"
    assert indents == [0, 2]
    assert next(tokens).type is tokenize.NEWLINE
    assert seen == [1]
    assert next(tokens).type is tokenize.DEDENT
    assert indents == [0]
    tokens.close()


def test_subclasses():
    class Source(str):
        def splitlines(self, *args):
            return ["custom"]

    assert port.parse(Source("x" * 300)).get_code() == "custom"

    class MyParser(Parser):
        def convert_leaf(self, *args):
            node = super().convert_leaf(*args)
            node.value = node.value.upper()
            return node

    grammar = port.load_grammar()
    parser = MyParser(grammar._pgen_grammar)
    assert parser.parse(grammar._tokenize("hello")).get_code() == "HELLO"


def test_pickle_and_copy(tmp_path: Path):
    path = tmp_path / "code.py"
    path.write_bytes(b"def f(x): return x\n")
    module = port.parse(path=path, cache=True, cache_path=tmp_path)
    cache.parser_cache.clear()
    loaded = port.parse(path=path, cache=True, cache_path=tmp_path)
    for other in [loaded, pickle.loads(pickle.dumps(module)), copy.deepcopy(module)]:
        assert other is not module
        assert other.get_code() == module.get_code()
        assert other.get_first_leaf().get_root_node() is other
    assert sys.modules[type(module).__module__] is tree
