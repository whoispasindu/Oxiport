"""Tests for what the port adds to the original."""

from __future__ import annotations

import copy
import io
import pickle
import subprocess
import sys
import threading
from collections.abc import Iterator
from importlib.metadata import version
from typing import Any

import pytest

import oxiport_sqlparse as sqlparse
from oxiport_sqlparse import _core, _live, fast, keywords, lexer
from oxiport_sqlparse import tokens as T

QUERY = "select a, b from t where a = 1; select 2"


@pytest.fixture
def default_lexer():
    """The default lexer, which goes back to its standard rules afterwards."""
    instance = lexer.Lexer.get_default_instance()
    yield instance
    instance.default_initialization()


def kinds(sql: str) -> list[Any]:
    return [kind for kind, value in lexer.tokenize(sql) if value.strip()]


def split_in_rust(sql: str) -> list[str] | None:
    return _core.split_text(sql, fast.lexicon(), False)


def format_in_rust(sql: str, **options: Any) -> str | None:
    options = sqlparse.formatter.validate_options(options)
    return _core.format_text(sql, fast.lexicon(), options, fast.limits())


def test_versions() -> None:
    assert sqlparse.__oxiport_version__ == version("oxiport-sqlparse")
    assert sqlparse.__version__ == sqlparse.__upstream_version__ == "0.6.1"


def test_never_imports_the_original() -> None:
    script = (
        "import sys, oxiport_sqlparse as s; s.format('select 1', reindent=True); assert 'sqlparse' not in sys.modules"
    )
    subprocess.run([sys.executable, "-c", script], check=True)


def test_ordinary_input_uses_rust() -> None:
    assert (
        format_in_rust(QUERY, reindent=True, keyword_case="upper")
        == "SELECT a,\n       b\nFROM t\nWHERE a = 1;\n\nSELECT 2"
    )
    assert split_in_rust(QUERY) == ["select a, b from t where a = 1;", "select 2"]
    assert _core.statements(QUERY, fast.lexicon()).next(fast.limits())[1] is True


@pytest.mark.parametrize("sql", ["select '\ud800'", "ſelect 1", "a joın b", "\ud800"])
def test_unusual_text_uses_python(sql: str) -> None:
    assert split_in_rust(sql) is None
    assert sqlparse.split(sql) == [sql]
    assert str(sqlparse.parse(sql)[0]) == sql


def test_low_recursion_limit_uses_python() -> None:
    limit = sys.getrecursionlimit()
    sys.setrecursionlimit(500)
    try:
        assert fast.lexicon() is None
    finally:
        sys.setrecursionlimit(limit)


@pytest.mark.parametrize("sql", ["quote '", "$$", "/*", '"', "(", "''" * 5000, "$a$ " * 5000, "case " * 5000])
def test_unclosed_input(sql: str) -> None:
    assert "".join(value for _, value in lexer.tokenize(sql)) == sql
    assert sqlparse.split(sql) == [sql.strip()]


def test_added_keywords(default_lexer: lexer.Lexer) -> None:
    table = {"FOO": T.Keyword}
    assert kinds("foo") == [T.Name]
    default_lexer.add_keywords(table)
    assert kinds("foo") == [T.Keyword]
    table["BAR"] = T.Keyword.DML
    assert kinds("foo bar") == [T.Keyword, T.Keyword.DML]
    table["BAR"] = T.Token.Foo
    assert kinds("foo bar") == [T.Keyword, T.Token.Foo]


def test_changed_builtin_keywords(monkeypatch: pytest.MonkeyPatch) -> None:
    assert kinds("foo") == [T.Name]
    monkeypatch.setitem(keywords.KEYWORDS, "FOO", T.Keyword.DDL)
    assert kinds("foo") == [T.Keyword.DDL]
    monkeypatch.undo()
    assert kinds("foo") == [T.Name]


def test_keywords_changed_during_a_call(monkeypatch: pytest.MonkeyPatch) -> None:
    def new_words() -> Iterator[tuple[str, Any]]:
        assert kinds("foo") == [T.Name]
        yield "FOO", T.Keyword.DDL

    monkeypatch.setitem(keywords.KEYWORDS, "FOO", T.Name)
    keywords.KEYWORDS.update(new_words())
    assert kinds("foo") == [T.Keyword.DDL]


def test_changed_rules(default_lexer: lexer.Lexer) -> None:
    default_lexer.set_SQL_REGEX([(r"\w+", T.Name), *keywords.SQL_REGEX])
    assert lexer.known_lexicon(default_lexer) is None
    assert kinds("select") == [T.Name]
    default_lexer.default_initialization()
    assert lexer.known_lexicon(default_lexer) is not None
    assert kinds("select") == [T.Keyword.DML]


def test_lexer_subclass() -> None:
    class Custom(lexer.Lexer):
        pass

    custom = Custom()
    custom.default_initialization()
    assert lexer.known_lexicon(custom) is None
    assert list(custom.get_tokens("a")) == [(T.Name, "a")]


def test_default_lexer_of_another_class(monkeypatch: pytest.MonkeyPatch) -> None:
    calls = []

    class Custom(lexer.Lexer):
        def __init__(self) -> None:
            self.lexicon = {}

        def get_tokens(self, text: Any, encoding: str | None = None) -> Any:
            calls.append((text, encoding))
            return super().get_tokens("".join(text) if isinstance(text, list) else text, encoding)

    custom = Custom()
    custom.default_initialization()
    monkeypatch.setattr(lexer.Lexer, "_default_instance", custom)
    assert sqlparse.split(["select 1;", "select 2"]) == ["select 1;", "select 2"]
    assert sqlparse.format(b"select '\xe9'", "latin-1", keyword_case="upper") == "SELECT 'é'"
    assert str(sqlparse.parse(b"'\xe9'", "latin-1")[0]) == "'é'"
    assert calls == [(["select 1;", "select 2"], None), (b"select '\xe9'", "latin-1"), (b"'\xe9'", "latin-1")]


@pytest.mark.parametrize("name", ["is_keyword", "get_tokens"])
def test_replaced_lexer_methods(default_lexer: lexer.Lexer, monkeypatch: pytest.MonkeyPatch, name: str) -> None:
    seen = []
    real = getattr(lexer.Lexer, name)

    def replacement(self: lexer.Lexer, value: str, *arguments: Any) -> Any:
        seen.append(value)
        return real(self, value, *arguments)

    assert lexer.known_lexicon(default_lexer) is not None
    monkeypatch.setattr(lexer.Lexer, name, replacement)
    assert lexer.known_lexicon(default_lexer) is None
    assert sqlparse.split("select 1") == ["select 1"]
    assert seen[0].startswith("select")


def test_lexer_copies(default_lexer: lexer.Lexer) -> None:
    assert kinds("select 1")
    expected = list(default_lexer.get_tokens(QUERY))
    assert list(copy.copy(default_lexer).get_tokens(QUERY)) == expected
    assert "".join(value for _, value in copy.deepcopy(default_lexer).get_tokens("1 + 2")) == "1 + 2"
    assert isinstance(pickle.loads(pickle.dumps(default_lexer)), lexer.Lexer)


def test_partly_initialized_lexer() -> None:
    partial = lexer.Lexer()
    assert list(partial.get_tokens("")) == []
    partial.set_SQL_REGEX(keywords.SQL_REGEX)
    assert [value for _, value in partial.get_tokens("1 + 2")] == ["1", " ", "+", " ", "2"]


def test_custom_filters() -> None:
    seen = []

    class Recorder:
        def process(self, statement: Any) -> Any:
            seen.append(statement.get_type())
            return statement

    stack = sqlparse.engine.FilterStack()
    stack.enable_grouping()
    stack.preprocess.append(sqlparse.filters.KeywordCaseFilter("upper"))
    stack.stmtprocess.append(Recorder())
    stack.postprocess.append(sqlparse.filters.SerializerUnicode())
    assert list(stack.run(QUERY)) == ["SELECT a, b FROM t WHERE a = 1;", "SELECT 2"]
    assert seen == ["SELECT", "SELECT"]


def test_limits_apply_to_the_next_statement(monkeypatch: pytest.MonkeyPatch) -> None:
    statements = sqlparse.parsestream("select 1; select (((1)))")
    assert str(next(statements)) == "select 1; "
    monkeypatch.setattr(sqlparse.engine.grouping, "MAX_GROUPING_DEPTH", 1)
    with pytest.raises(sqlparse.exceptions.SQLParseError, match=r"Maximum grouping depth exceeded \(1\)\."):
        next(statements)


@pytest.mark.parametrize("source", [b"select 'caf\xc3\xa9'", b"select 'caf\xe9'", io.StringIO("select 'café'")])
def test_input_types(source: Any) -> None:
    assert sqlparse.format(source, keyword_case="upper") == "SELECT 'café'"


@pytest.mark.parametrize("source", [None, 5, ["select 1"], bytearray(b"select 1")])
def test_wrong_input_types(source: Any) -> None:
    for function in (sqlparse.split, sqlparse.format, sqlparse.parse):
        with pytest.raises(TypeError, match="Expected text or file-like object"):
            function(source)


def test_huge_indentation() -> None:
    assert sqlparse.format("select a, b", reindent=True, indent_width=1_000_000).startswith("select a,")


def test_huge_output_uses_python() -> None:
    end = "x" * 40_000_000
    options = {"truncate_strings": 2, "truncate_char": end}
    assert format_in_rust("select 'abc'", **options) == f"select 'ab{end}'"
    assert format_in_rust("select " + "'abc', " * 10, **options) is None


def test_many_statements() -> None:
    sql = "select a, b from t where x = 1;\n" * 20_000
    assert len(sqlparse.split(sql)) == 20_000
    assert sqlparse.format(sql, reindent=True).count("\nwhere") == 20_000


def test_threads() -> None:
    expected = sqlparse.format(QUERY * 50, reindent=True)
    results: list[str] = []
    threads = [
        threading.Thread(target=lambda: results.append(sqlparse.format(QUERY * 50, reindent=True))) for _ in range(16)
    ]
    for thread in threads:
        thread.start()
    for thread in threads:
        thread.join()
    assert results == [expected] * 16


def test_command_line() -> None:
    command = [sys.executable, "-m", "oxiport_sqlparse", "-k", "upper", "-"]
    result = subprocess.run(command, input="select 1", capture_output=True, text=True, check=True)
    assert result.stdout.strip() == "SELECT 1"


def test_core_returns_none_for_unknown_keywords() -> None:
    assert _core.Lexicon.build([{"FOO": "not a token type"}]) is None


def test_copies_do_not_look_like_changes_to_the_library() -> None:
    copy.copy(sqlparse.parse("select 1")[0].tokens[0])
    assert _live._same.are_same(len(_live._contents))
