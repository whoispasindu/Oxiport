"""Tests specific to the oxiport-inflect port, without inflect installed."""

from __future__ import annotations

import decimal
import inspect
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor

import pytest
import typeguard

import oxiport_inflect as port


def test_fallback_non_ascii_and_long_text():
    p = port.engine()
    long_word = "a" * 205 + "cat"
    assert p.plural("café") == "cafés"
    assert p.singular_noun("cafés") == "café"
    assert p.plural(long_word) == "a" * 205 + "cats"
    assert p.singular_noun("a" * 205 + "cats") == long_word


def test_subclass_override():
    class Shout(port.engine):
        def postprocess(self, orig: str, inflected: object) -> str:
            return super().postprocess(orig, inflected).upper()

    p = Shout()
    assert p.plural("cat") == "CATS"
    assert p.singular_noun("cats") == "CAT"


def test_user_rules():
    plain = port.engine()
    plain.defnoun("kin", "kine")
    plain.defnoun("URL", "URLs", case="preserve")
    plain.defverb("foobar", "feebar", "foobar", "feebar", "foobars", "feebar")
    plain.defadj("red", "gules")
    plain.defa("euler")
    plain.defan("cat")
    assert (plain.plural("kin"), plain.singular_noun("kine"), plain.plural("URL")) == ("kine", "kin", "URLs")
    assert (plain.plural_verb("foobars"), plain.plural_adj("red")) == ("feebar", "gules")
    assert (plain.a("euler"), plain.a("cat")) == ("a euler", "an cat")

    regex = port.engine()
    regex.defnoun("(.*)x", "$1xen")
    regex.defverb("(.*)zz", "$1zzed", "(.*)zz", "$1zzed", "(.*)zzes", "$1zzed")
    regex.defadj("(.*)ish", "$1esque")
    regex.defa("eul.*")
    regex.defan("c.+")
    assert (regex.plural("regex"), regex.plural_verb("buzzes"), regex.plural_adj("bluish")) == (
        "regexen",
        "buzzed",
        "bluesque",
    )
    assert (regex.a("euler"), regex.a("cat")) == ("a euler", "an cat")


def test_classical_and_num():
    p = port.engine()
    assert (p.plural("formula"), p.plural("person"), p.plural("buffalo"), p.plural("cat", 0), p.plural("Henry")) == (
        "formulas",
        "people",
        "buffaloes",
        "cats",
        "Henrys",
    )
    p.classical(all=True)
    assert (p.plural("formula"), p.plural("person"), p.plural("buffalo"), p.plural("cat", 0)) == (
        "formulae",
        "persons",
        "buffalo",
        "cat",
    )
    p.classical(all=False, names=False)
    assert p.plural("Henry") == "Henries"
    assert p.num(1) == "1"
    assert (p.plural("cat"), p.no("cat")) == ("cat", "1 cat")
    assert p.num(3, show=False) == ""
    assert (p.plural("cat"), p.no("cat")) == ("cats", "3 cats")
    assert p.num() == ""
    assert (p.plural("cat"), p.no("cat")) == ("cats", "no cats")


@pytest.mark.parametrize(
    ("method", "args"),
    [
        ("plural", (123,)),
        ("plural", ("",)),
        ("singular_noun", ("",)),
        ("compare", ("cat", "")),
        ("a", (None,)),
        ("ordinal", ("",)),
        ("number_to_words", (None,)),
        ("join", ([1, "cat"],)),
    ],
)
def test_type_errors(method: str, args: tuple[object, ...]):
    with pytest.raises(typeguard.TypeCheckError):
        getattr(port.engine(), method)(*args)


@pytest.mark.parametrize(
    ("method", "args", "kwargs", "error"),
    [
        ("num", ("abc",), {}, port.BadNumValueError),
        ("ordinal", ("11 11",), {}, port.BadNumValueError),
        ("number_to_currency", ("ten",), {}, port.BadNumValueError),
        ("gender", ("unknown",), {}, port.BadGenderError),
        ("singular_noun", ("they",), {"gender": "unknown"}, port.BadGenderError),
        ("number_to_words", (123,), {"group": 4}, port.BadChunkingOptionError),
        ("number_to_words", (123,), {"group": -1}, port.BadChunkingOptionError),
        ("number_to_words", (10**36,), {}, port.NumOutOfRangeError),
        ("classical", (), {"unknown": True}, port.UnknownClassicalModeError),
    ],
)
def test_exceptions(method: str, args: tuple[object, ...], kwargs: dict[str, object], error: type[Exception]):
    with pytest.raises(error):
        getattr(port.engine(), method)(*args, **kwargs)


def test_module_table_mutation_and_lazy_typeguard():
    assert "pl_sb_irregular" in dir(port)
    table_code = (
        "import oxiport_inflect as p; assert p.pl_sb_irregular['child'] == 'children'; "
        "p.pl_sb_irregular['cat'] = 'catz'; assert p.engine().plural('cat') == 'catz'"
    )
    subprocess.run([sys.executable, "-c", table_code], check=True)
    lazy_code = (
        "import sys, oxiport_inflect as p; assert 'typeguard' not in sys.modules; "
        "assert p.engine().plural('cat') == 'cats'; assert 'typeguard' not in sys.modules"
    )
    subprocess.run([sys.executable, "-c", lazy_code], check=True)


def test_threads_share_engine():
    p = port.engine()

    def work():
        return [
            (
                p.plural("child"),
                p.singular_noun("children"),
                p.a("hour"),
                p.compare("cat", "cats"),
                p.present_participle("runs"),
                p.ordinal(42),
                p.number_to_words(12345),
                p.number_to_currency(19.99),
                p.join(["ant", "bee", "fly"]),
            )
            for _ in range(50)
        ]

    expected = work()
    with ThreadPoolExecutor(max_workers=8) as pool:
        results = [future.result() for future in [pool.submit(work) for _ in range(8)]]
    assert results == [expected] * 8


def test_review_fixes():
    p = port.engine()
    assert p.singular_noun("they of moose", gender="feminine") == "it of moose"
    with pytest.raises(typeguard.TypeCheckError):
        p.number_to_words("th", zero="th")
    with decimal.localcontext() as ctx:
        ctx.prec = 4
        with pytest.raises(port.BadNumValueError):
            p.number_to_currency(1000)
    exc_code = (
        "import pytest, oxiport_inflect as p; MyError = type('MyError', (Exception,), {}); "
        "p.BadNumValueError = MyError; assert p.BadNumValueError is MyError; "
        "pytest.raises(MyError, p.engine().num, 'abc')"
    )
    subprocess.run([sys.executable, "-c", exc_code], check=True)


def test_public_method_signatures():
    orig = port.original.engine
    names = [n for n in dir(orig) if not n.startswith("_") and n in vars(port.engine) and callable(getattr(orig, n))]
    assert names
    for name in names:
        got = inspect.signature(getattr(port.engine, name), follow_wrapped=False)
        exp = inspect.signature(getattr(orig, name).__wrapped__)
        assert [(p.name, p.kind, p.default, p.annotation) for p in got.parameters.values()] == [
            (p.name, p.kind, p.default, p.annotation) for p in exp.parameters.values()
        ]
        assert got.return_annotation == exp.return_annotation
