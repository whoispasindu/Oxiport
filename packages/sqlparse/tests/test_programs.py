"""Whole programs: in several interpreters, and with changes to the library."""

from __future__ import annotations

import subprocess
import sys
from importlib.metadata import PackageNotFoundError, version

import pytest

WORK = r"""
import LIB
QUERY = "select a, b from t where x = 1 and y in (1, 2); update t set a = 2"
def show(**options):
    print(LIB.split(QUERY), LIB.format(QUERY, **options))
    print([[type(token).__name__ for token in statement.tokens] for statement in LIB.parse(QUERY)])
show(reindent=True, keyword_case="upper")
print([(token.value, str(token.ttype)) for statement in LIB.parse(QUERY) for token in statement.flatten()])
try:
    LIB.format(QUERY, reindent=3)
except LIB.exceptions.SQLParseError as error:
    print(error, LIB.__version__)
"""

INTERPRETERS = """
import sys
try:
    import _interpreters as interpreters
except ImportError:
    import _xxsubinterpreters as interpreters

def create(kind):
    if kind == "isolated":
        return interpreters.create()
    try:
        return interpreters.create("legacy")
    except TypeError:
        return interpreters.create(isolated=False) if sys.version_info >= (3, 10) else interpreters.create()

code, kind, order = sys.argv[1:]
for place in order.split():
    if place == "main":
        exec(code, {"__name__": "__main__"})
    else:
        interpreters.run_string(create(kind), code)
    print("=====", flush=True)
"""

CHANGES = {
    "replaced function": r"""
import LIB
QUERY = "select a, b from t where x = 1 and y in (1, 2); update t set a = 2"
def show(**options):
    print(LIB.split(QUERY), LIB.format(QUERY, **options))
    print([[type(token).__name__ for token in statement.tokens] for statement in LIB.parse(QUERY)])

from LIB.engine import grouping
old, grouping.group_where = grouping.group_where, lambda tokens: None
show(reindent=True)
grouping.group_where = old
show(reindent=True)
""",
    "replaced classes": r"""
import LIB
QUERY = "select a, b from t where x = 1 and y in (1, 2); update t set a = 2"
def show(**options):
    print(LIB.split(QUERY), LIB.format(QUERY, **options))
    print([[type(token).__name__ for token in statement.tokens] for statement in LIB.parse(QUERY)])

from LIB import filters, sql
from LIB.engine import filter_stack
class Splitter(filter_stack.StatementSplitter):
    def process(self, stream):
        return list(super().process(stream))[:1]
class Where(sql.Where):
    pass
Where.__name__ = "Mine"
filter_stack.StatementSplitter = Splitter
sql.Where = Where
show(reindent=True)
filters.ReindentFilter = None
try:
    show(reindent=True)
except TypeError as error:
    print(error)
""",
    "replaced methods": r"""
import LIB
QUERY = "select a, b from t where x = 1 and y in (1, 2); update t set a = 2"
def show(**options):
    print(LIB.split(QUERY), LIB.format(QUERY, **options))
    print([[type(token).__name__ for token in statement.tokens] for statement in LIB.parse(QUERY)])

from LIB import filters, sql
from LIB.engine import StatementSplitter
old = filters.KeywordCaseFilter.process
filters.KeywordCaseFilter.process = lambda self, stream: old(self, ((kind, text + "!") for kind, text in stream))
show(keyword_case="upper")
filters.KeywordCaseFilter.process = old
show(keyword_case="upper")
StatementSplitter._change_splitlevel = lambda self, kind, text: 1
show()
sql.Token.__str__ = lambda self: "T"
show(reindent=True)
""",
    "replaced options": r"""
import LIB
QUERY = "select a, b from t where x = 1 and y in (1, 2); update t set a = 2"
def show(**options):
    print(LIB.split(QUERY), LIB.format(QUERY, **options))
    print([[type(token).__name__ for token in statement.tokens] for statement in LIB.parse(QUERY)])

from LIB import formatter
old = formatter.validate_options
formatter.validate_options = lambda options: {**old(options), "keyword_case": "upper"}
show()
""",
}


def run(code: str, *arguments: str) -> str:
    command = [sys.executable, "-X", "utf8", "-c", code, *arguments]
    result = subprocess.run(command, capture_output=True, text=True, encoding="utf-8")
    assert result.returncode == 0, result.stderr
    return result.stdout


def has_original() -> bool:
    try:
        return bool(version("sqlparse"))
    except PackageNotFoundError:
        return False


def test_versions():
    code = "import LIB; print(LIB.__version__, LIB.__upstream_version__, LIB.__oxiport_version__)"
    upstream, same, own = run(code.replace("LIB", "oxiport_sqlparse")).split()
    assert upstream == same == "0.6.1"
    assert own == version("oxiport-sqlparse")


@pytest.mark.parametrize("order", ["main other main", "other main other"])
@pytest.mark.parametrize("kind", ["shared", "isolated"])
def test_subinterpreters(kind: str, order: str):
    code = WORK.replace("LIB", "oxiport_sqlparse") + "sys = __import__('sys'); sys.stdout.flush()"
    first, second, third, rest = run(INTERPRETERS, code, kind, order).split("=====\n")
    assert first.strip()
    assert first == second == third
    assert not rest.strip()


@pytest.mark.skipif(not has_original(), reason="compares with the original")
@pytest.mark.parametrize("name", ["nothing", *CHANGES])
def test_changed_library(name: str):
    code = CHANGES.get(name, WORK)
    ours = run(code.replace("LIB", "oxiport_sqlparse")).replace("oxiport_sqlparse", "sqlparse")
    assert ours == run(code.replace("LIB", "sqlparse"))
