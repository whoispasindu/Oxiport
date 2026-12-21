"""Compares the port with the original on random SQL and random options."""

from __future__ import annotations

import random
from collections.abc import Callable
from typing import Any

import pytest

import oxiport_sqlparse as port

original = pytest.importorskip("sqlparse")

WORD_LIST = """
select from where and or not in null is as on join by group order having limit between like case when then else end
if for loop while begin declare create table view function insert into values update set delete union all with over
distinct exists interval timestamp date int varchar primary key drop alter current_date day true commit go foo bar a b c
t1 x1 _x users count sum @var :p :1 %s %(name)s ? $1 #tmp @@x "q" `bt` [br] 'str' 'it''s' 'a\\'b' '' E'x' $$body$$ $t$
1 2.5 .5 1e10 -1 0x1F = <> != <= ~* + - * / % || :: := -> ->> , , , ; ; ( ) ( ) ( ) [ ] . { } /*c*/ /* */ /*+h*/ ' " `
\\ $ @ ! é ñame Größe 日本 ſet K İ \x00
"""
WORDS = WORD_LIST.split()
PHRASES = [
    *(
        "left outer join",
        "union all",
        "group by",
        "order  by",
        "ORDER\tBY",
        "not null",
        "end if",
        "end loop",
        "end case",
    ),
    *("create or replace", "double precision", "at time zone 'UTC'", "nulls last", "lateral view explode", "foreach"),
    *("-- c\n", "# c\n", "--+ hint\n", "/* m\nl */", "a between b and c", "\x85", "\u2028", "\x1c", "\xa0"),
]
SPACES = [" "] * 12 + ["\n", "\n\n", "\r\n", "\r", "\t", "", "", ""]
NAMES = ["a", "foo", "t.x", "s.t.c", '"Q"', "users", "Name", "long_column_name"]
VALUES = [
    "1",
    "2.5",
    "'s'",
    "null",
    "current_date",
    "*",
    "%s",
    "date '2020-01-01'",
    "interval '1' day",
    "x::int",
    "a[1]",
]
OPTIONS: dict[str, list[Any]] = {
    "keyword_case": ["upper", "lower", "capitalize"],
    "identifier_case": ["upper", "lower", "capitalize"],
    "output_format": ["python", "php", "sql"],
    "strip_comments": [True],
    "use_space_around_operators": [True],
    "strip_whitespace": [True],
    "truncate_strings": [2, 3, 10],
    "truncate_char": ["", "…"],
    "indent_columns": [True],
    "reindent": [True],
    "reindent_aligned": [True],
    "indent_after_first": [True],
    "indent_tabs": [True],
    "indent_width": [1, 4, 8],
    "wrap_after": [0, 1, 10, 40, 80],
    "comma_first": [True],
    "compact": [True],
    "right_margin": [20],
}


def random_words(rng: random.Random) -> str:
    parts = []
    for _ in range(rng.choice([3, 8, 15, 30])):
        word = rng.choice(PHRASES if rng.random() < 0.2 else WORDS)
        parts += [word.upper() if rng.random() < 0.3 else word, rng.choice(SPACES)]
    return "".join(parts)


def random_value(rng: random.Random, depth: int) -> str:
    kind = rng.randrange(8 if depth < 3 else 2)
    if kind == 0:
        return rng.choice(NAMES)
    if kind == 1:
        return rng.choice(VALUES)
    if kind == 2:
        return f"{random_value(rng, depth + 1)} {rng.choice('+-*/')} {random_value(rng, depth + 1)}"
    if kind == 3:
        arguments = ", ".join(random_value(rng, depth + 1) for _ in range(rng.randrange(4)))
        return f"foo({arguments}){rng.choice(['', ' over (partition by a order by b desc)'])}"
    if kind == 4:
        branches = " ".join(
            f"when {random_condition(rng, depth + 1)} then {random_value(rng, depth + 1)}"
            for _ in range(rng.randint(1, 3))
        )
        return f"case {branches} else {random_value(rng, depth + 1)} end"
    if kind == 5:
        return f"({random_value(rng, depth + 1)})"
    if kind == 6:
        return f"({random_query(rng, depth + 1)})"
    return f"{random_value(rng, depth + 1)}{rng.choice([' as ', ' '])}{rng.choice(NAMES)}"


def random_condition(rng: random.Random, depth: int) -> str:
    left, right = random_value(rng, depth + 1), random_value(rng, depth + 1)
    if depth < 3 and rng.random() < 0.4:
        return f"{random_condition(rng, depth + 1)} {rng.choice(['and', 'OR'])} {random_condition(rng, depth + 1)}"
    if rng.random() < 0.2:
        return f"{left} between {right} and 5"
    return f"{left} {rng.choice(['=', '<', '>=', 'like', 'is not', 'in'])} {right}"


def random_query(rng: random.Random, depth: int = 0) -> str:
    columns = ", ".join(random_value(rng, depth + 1) for _ in range(rng.randint(1, 4)))
    query = f"select {columns} from {rng.choice(NAMES)} u"
    if rng.random() < 0.4:
        query += f" left join {rng.choice(NAMES)} on {random_condition(rng, depth + 1)}"
    if rng.random() < 0.6:
        query += f" where {random_condition(rng, depth + 1)}"
    return query + rng.choice(["", " group by a, b", " order by a desc, b", " limit 10"])


def random_script(rng: random.Random) -> str:
    makers = [random_query, random_words, lambda rng: "insert into t (a, b) values (1, 'x'), (foo(2), null)"]
    return rng.choice(["; ", ";\n", ";\n\n"]).join(rng.choice(makers)(rng) for _ in range(rng.randint(1, 3)))


def random_options(rng: random.Random) -> dict[str, Any]:
    names = rng.sample(list(OPTIONS), rng.choice([1, 2, 3, 6]))
    return {name: rng.choice(OPTIONS[name]) for name in names}


def describe(token: Any) -> list[Any]:
    """Everything about a token and the tokens inside it."""
    flags = token.is_group, token.is_keyword, token.is_whitespace, token.is_newline
    children = [(describe(child), child.parent is token) for child in token.tokens] if token.is_group else None
    return [type(token).__name__, repr(token.ttype), token.value, token.normalized, str(token), flags, children]


def outcome(call: Callable[[], Any]) -> Any:
    try:
        return call()
    except Exception as error:
        return type(error).__name__, str(error)


@pytest.mark.parametrize("seed", range(20))
def test_same_results(seed: int) -> None:
    rng = random.Random(seed)
    for _ in range(25):
        sql = random_script(rng)
        options = random_options(rng)
        calls: list[Callable[[Any], Any]] = [
            lambda module, sql=sql: [(repr(kind), value) for kind, value in module.lexer.tokenize(sql)],
            lambda module, sql=sql: [module.split(sql), module.split(sql, strip_semicolon=True)],
            lambda module, sql=sql: [[describe(tree), tree.get_type()] for tree in module.parse(sql)],
            lambda module, sql=sql, options=options: module.format(sql, **options),
        ]
        for call in calls:
            expected = outcome(lambda call=call: call(original))
            assert outcome(lambda call=call: call(port)) == expected, (sql, options)


@pytest.mark.parametrize("sql", ["×(1)", "×.a", "a.×b", "×a", "@×", "$×$;$×$", "$×a$ ; $×a$", "GO\x1c2 a", "GO\x1f2 a"])
def test_same_odd_characters(sql: str) -> None:
    assert port.split(sql) == original.split(sql)
    assert [describe(tree) for tree in port.parse(sql)] == [describe(tree) for tree in original.parse(sql)]


@pytest.mark.parametrize("limits", [(None, None), (0, 5), (2, None), (100, 3), (-1, 1), (1.5, 2.5), (True, 10**30)])
def test_same_limits(monkeypatch: pytest.MonkeyPatch, limits: tuple[Any, Any]) -> None:
    for module in (original, port):
        monkeypatch.setattr(module.engine.grouping, "MAX_GROUPING_DEPTH", limits[0])
        monkeypatch.setattr(module.engine.grouping, "MAX_GROUPING_TOKENS", limits[1])
    for sql in ("select a", "select ((1)), a", "((((1))))", ""):
        expected = outcome(lambda sql=sql: original.format(sql, reindent=True))
        assert outcome(lambda sql=sql: port.format(sql, reindent=True)) == expected


@pytest.mark.parametrize("depth", [50, 59, 61, 99, 101, 300])
@pytest.mark.parametrize("pair", ["()", "[]", ("case when ", " end"), ("begin ", " end ")])
def test_same_depth(depth: int, pair: tuple[str, str]) -> None:
    sql = f"select {pair[0] * depth}1{pair[1] * depth}"
    for options in ({"reindent": True}, {"reindent_aligned": True}, {"keyword_case": "upper"}):
        expected = outcome(lambda options=options: original.format(sql, **options))
        assert outcome(lambda options=options: port.format(sql, **options)) == expected
