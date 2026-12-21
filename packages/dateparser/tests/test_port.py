from __future__ import annotations

import copy
import pickle
import subprocess
import sys
import threading
from collections.abc import Callable, Iterator
from concurrent.futures import ThreadPoolExecutor
from contextlib import AbstractContextManager
from datetime import datetime
from types import ModuleType
from typing import Any

import dateparser
import pytest
import regex

from oxiport_dateparser import _chars, _language
from oxiport_dateparser import date as dp_date
from oxiport_dateparser import parser as dp_parser
from oxiport_dateparser.data import language_order
from oxiport_dateparser.languages import locale as dp_locale
from oxiport_dateparser.languages.loader import default_loader

OriginalFactory = Callable[[], AbstractContextManager[ModuleType]]

FIXED_BASE = datetime(2024, 6, 15, 14, 30, 45)
THREAD_SAMPLES: tuple[tuple[list[str], str], ...] = (
    (["en"], "2024-06-15"),
    (["en"], "Wednesday, June 15, 2024 at 3:45:30 PM"),
    (["en"], "3 days ago"),
    (["en"], "15 June 2024 14:30:00 EST"),
    (["en"], "April MMX"),
    (["en"], "2024 Q2"),
    (["en"], "not a date at all"),
    (["fr"], "15 juin 2024 14:30"),
    (["ru"], "15 \u0438\u044e\u043d\u044f 2024 14:30"),
    (["zh"], "2024\u5e746\u670815\u65e5"),
)


class _StrSubclass(str):
    pass


def _normalize(data: Any) -> tuple[Any, ...]:
    dt = data["date_obj"]
    pod = data.part_of_day
    norm_dt = (
        None
        if dt is None
        else (
            dt.replace(tzinfo=None),
            type(dt).__name__,
            dt.utcoffset() if dt.tzinfo is not None else None,
            repr(dt.tzinfo),
        )
    )
    return (
        "ok",
        norm_dt,
        data["period"],
        data["locale"],
        data["parts"],
        None if pod is None else (type(pod).__name__, pod.value),
    )


def _parse_one(module: ModuleType, langs: list[str], text: str) -> tuple[Any, ...]:
    try:
        data = module.DateDataParser(languages=langs, settings={"RELATIVE_BASE": FIXED_BASE}).get_date_data(text)
    except Exception as exc:
        return ("error", type(exc).__name__, str(exc))
    return _normalize(data)


def _copy_and_pickle(module: ModuleType, shortname: str) -> tuple[Any, Any]:
    loc = module.DateDataParser._get_locale_loader().get_locale(shortname)
    try:
        copied = copy.deepcopy(loc)
        copy_res: Any = ("ok", copied.shortname, dict(copied.info))
    except Exception as exc:
        copy_res = ("error", type(exc).__name__, str(exc))
    try:
        blob = pickle.dumps(loc)
        restored = pickle.loads(blob)
        pickle_res: Any = ("ok", restored.shortname, dict(restored.info))
    except Exception as exc:
        pickle_res = ("error", type(exc).__name__, str(exc))
    return copy_res, pickle_res


def test_patched_sanitize_date(monkeypatch: pytest.MonkeyPatch) -> None:
    calls: list[str] = []
    real_sanitize = dp_date.sanitize_date

    def patched_sanitize(date_string: str) -> str:
        calls.append(date_string)
        return "2019-07-04" if date_string == "15 June 2024" else real_sanitize(date_string)

    monkeypatch.setattr(dp_date, "sanitize_date", patched_sanitize)
    data = dateparser.DateDataParser(languages=["en"]).get_date_data("15 June 2024")
    assert calls == ["15 June 2024"]
    assert data["date_obj"] == datetime(2019, 7, 4, 0, 0)


def test_patched_locale_simplify(monkeypatch: pytest.MonkeyPatch) -> None:
    calls: list[str] = []
    real_simplify = dp_locale.Locale._simplify

    def patched_simplify(self: dp_locale.Locale, date_string: str, settings: Any = None) -> str:
        calls.append(date_string)
        if "15 june 2024" in date_string.lower():
            return "2018-08-08"
        return real_simplify(self, date_string, settings=settings)

    monkeypatch.setattr(dp_locale.Locale, "_simplify", patched_simplify)
    data = dateparser.DateDataParser(languages=["en"]).get_date_data("15 June 2024")
    assert calls
    assert data["date_obj"] == datetime(2018, 8, 8, 0, 0)


def test_patched_parser_now(monkeypatch: pytest.MonkeyPatch) -> None:
    calls: list[Any] = []
    fixed_now = datetime(2021, 5, 10, 12, 0, 0)

    def patched_now(settings: Any, tz: Any = None) -> datetime:
        calls.append((settings, tz))
        return fixed_now

    monkeypatch.setattr(dp_parser, "_now", patched_now)
    data = dateparser.DateDataParser(languages=["en"]).get_date_data("June 20")
    assert calls
    assert data["date_obj"] == datetime(2021, 6, 20, 0, 0)


def test_date_data_parser_subclass_override() -> None:
    calls: list[str] = []

    class CustomParser(dateparser.DateDataParser):
        def _get_applicable_locales(self, date_string: str, ignore_surrounding_text: bool = False) -> Iterator[Any]:
            calls.append(date_string)
            yield self._get_locale_loader().get_locale("fr")

    data = CustomParser(languages=["en"]).get_date_data("15 juin 2024")
    assert calls == ["15 juin 2024"]
    assert data["date_obj"] == datetime(2024, 6, 15, 0, 0)
    assert data["locale"] == "fr"


def test_python_fallback_strings(original: OriginalFactory) -> None:
    samples = (
        " " * 391 + "2024-06-15",
        "2024-06-15" + " " * 391,
        "x" * 401,
        " " * 4990 + "2024-06-15",
        "x" * 5000,
        "2024-06-15 \ud800",
        "\udcff",
        _StrSubclass("2024-06-15"),
        _StrSubclass("15 June 2024"),
        "2024-06-15\n",
        "15 June 2024\r\n14:30",
        "June\n15, 2024",
    )
    assert len(samples[0]) == 401
    assert len(samples[3]) == 5000
    with original() as orig:
        orig_results = [_parse_one(orig, ["en"], text) for text in samples]
    port_results = [_parse_one(dateparser, ["en"], text) for text in samples]
    assert port_results == orig_results


def test_rare_text(original: OriginalFactory) -> None:
    samples = (
        "5 May 2020 10:00 \u0131st",
        "copyr\u0131ght MMV",
        "1 \u03f5\u03b2\u03b4 \u03c0\u03c1\u03b9\u03bd",
        "!" * 391 + " MMX UTC",
        "\ufdfa" * 30 + " 5 May 2020",
        "1" + ":00" * 133,
        "\u0665 \u0645\u0627\u064a\u0648 \u0662\u0660\u0662\u0660",
    )
    languages = ["en", "el", "tr", "ko", "ar"]
    with original() as orig:
        orig_results = [_parse_one(orig, languages, text) for text in samples]
    assert [_parse_one(dateparser, languages, text) for text in samples] == orig_results


def test_case_rule_of_the_core_matches_regex() -> None:
    letters: set[str] = set()
    for shortname in language_order:
        letters.update(_language.describe(default_loader.get_locale(shortname))["letters"].lower())
    letters.discard("\n")
    text = "".join(
        char
        for char in map(chr, (*range(0xD800), *range(0xE000, 0x20000)))
        if char == char.lower() and (char.isascii() or _chars.describe(char))
    )
    for letter in sorted(letters):
        found = set(regex.findall(regex.escape(letter), text, regex.IGNORECASE))
        assert found <= {letter, *("\u03c2\u03c3" if letter in "\u03c2\u03c3" else "")}, ascii(letter)


def test_locale_subclass_from_the_loader(monkeypatch: pytest.MonkeyPatch) -> None:
    class Refusing(dp_locale.Locale):
        def is_applicable(self, *args: Any, **kwargs: Any) -> bool:
            return False

    loader = dateparser.DateDataParser._get_locale_loader()
    english = loader.get_locale("en")
    monkeypatch.setitem(loader._loaded_locales, "en", Refusing("en", english.info))
    assert dateparser.parse("10 January 2020", languages=["en"]) is None


def test_multithreaded_parsing() -> None:
    baseline = [_parse_one(dateparser, langs, text) for langs, text in THREAD_SAMPLES]
    threads = 10
    barrier = threading.Barrier(threads)

    def worker(_: int) -> list[tuple[Any, ...]]:
        barrier.wait(timeout=10)
        return [_parse_one(dateparser, langs, text) for langs, text in THREAD_SAMPLES]

    with ThreadPoolExecutor(max_workers=threads) as pool:
        results = list(pool.map(worker, range(threads)))
    for worker_result in results:
        assert worker_result == baseline


@pytest.mark.parametrize("shortname", ["en", "fr"])
def test_locale_deepcopy_and_pickle(original: OriginalFactory, shortname: str) -> None:
    _parse_one(dateparser, [shortname], "2024-06-15")
    with original() as orig:
        _parse_one(orig, [shortname], "2024-06-15")
        orig_res = _copy_and_pickle(orig, shortname)
    port_res = _copy_and_pickle(dateparser, shortname)
    assert port_res == orig_res


def test_original_dateparser_not_imported() -> None:
    code = (
        "import sys, oxiport_dateparser as dp; "
        "dp.parse('2024-06-15', languages=['en']); "
        "dp.parse('3 days ago', languages=['en']); "
        "dp.parse('15 June 2024 14:30 EST', languages=['en']); "
        "dp.parse('April MMX', languages=['en']); "
        "dp.parse('2024 Q2', languages=['en']); "
        "dp.parse('1700000000', languages=['en']); "
        "dp.parse('June 15, 2024'); "
        "loaded = [n for n in sys.modules if n == 'dateparser' or n.startswith('dateparser.')]; "
        "assert not loaded, loaded"
    )
    subprocess.run([sys.executable, "-c", code], check=True)
