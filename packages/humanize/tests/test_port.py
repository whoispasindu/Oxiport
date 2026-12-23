"""Results that the original gives, for cases that its own tests leave out."""

from __future__ import annotations

import datetime as dt
import doctest
import gettext
import importlib
import inspect
import struct
import subprocess
import sys
import threading
from pathlib import Path

import pytest
from freezegun import freeze_time

import oxiport_humanize as humanize
from oxiport_humanize import _live

MODULES = ["filesize", "i18n", "lists", "number", "time"]


@pytest.fixture(autouse=True)
def reset():
    yield
    humanize.deactivate()


def module(name: str):
    return importlib.import_module(f"oxiport_humanize.{name}")


def is_done_by_rust(name: str, *arguments: object) -> bool:
    return getattr(_live.rust, name)(*arguments) is not None


@pytest.mark.parametrize("name", MODULES)
def test_examples(name: str, monkeypatch: pytest.MonkeyPatch):
    monkeypatch.setitem(sys.modules, "humanize", humanize)
    monkeypatch.setitem(sys.modules, "humanize.time", module("time"))
    failed, _ = doctest.testmod(module(name))
    assert failed == 0


@pytest.mark.parametrize(
    ("call", "expected"),
    [
        (lambda: humanize.naturalsize(999999), "1.0 MB"),
        (lambda: humanize.naturalsize(-1000), "-1.0 kB"),
        (lambda: humanize.naturalsize(1024**10, binary=True), "1.0 QiB"),
        (lambda: humanize.naturalsize("-1"), "-1 Byte"),
        (lambda: humanize.naturalsize(0.9999), "0 Bytes"),
        (lambda: humanize.naturalsize(2500, format="%.0f"), "2 kB"),
        (lambda: humanize.naturalsize(1e40), "10000000000.0 QB"),
        (lambda: humanize.intcomma(98933954293719.625), "98,933,954,293,719.62"),
        (lambda: humanize.intcomma(-0.0), "-0.0"),
        (lambda: humanize.intcomma("-1,234,567.50"), "-1,234,567.5"),
        (lambda: humanize.intcomma(0.125, 2), "0.12"),
        (lambda: humanize.intcomma(1e16), "1e+16"),
        (lambda: humanize.intcomma(True), "1"),
        (lambda: humanize.intword(999999999), "1.0 billion"),
        (lambda: humanize.intword(-(2**63)), "-9.2 quintillion"),
        (lambda: humanize.intword("1.5"), "1.5"),
        (lambda: humanize.intword(10**100), "1.0 googol"),
        (lambda: humanize.ordinal(-1), "-1th"),
        (lambda: humanize.ordinal(2.9), "2nd"),
        (lambda: humanize.fractional(-1.5), "-1 1/2"),
        (lambda: humanize.fractional(-0.5), "-1/2"),
        (lambda: humanize.fractional(0.9999999), "1"),
        (lambda: humanize.fractional(3.14159), "3 16/113"),
        (lambda: humanize.scientific("-0"), "-0.00 x 10⁰"),
        (lambda: humanize.scientific(9.999), "1.00 x 10¹"),
        (lambda: humanize.metric(999.9, "V"), "1.00 kV"),
        (lambda: humanize.metric(-0.0, "V"), "-0.00 V"),
        (lambda: humanize.metric(45, "°"), "45.0°"),
        (lambda: humanize.metric(1e33), "1.00 x 10³³"),
        (lambda: humanize.naturaldelta(150), "2 minutes"),
        (lambda: humanize.naturaldelta("90"), "2 minutes"),
        (lambda: humanize.naturaldelta("90.5"), "90.5"),
        (lambda: humanize.naturaldelta(dt.timedelta(365 * 1234)), "1,234 years"),
        (lambda: humanize.naturaldelta(0.0015, minimum_unit="Milliseconds"), "1 millisecond"),
        (lambda: humanize.naturaltime(-3.5), "4 seconds ago"),
        (lambda: humanize.naturaltime(dt.timedelta(seconds=-3)), "3 seconds from now"),
        (lambda: humanize.precisedelta(dt.timedelta(1, 1.5), minimum_unit="years"), "0 years and 1500000 microseconds"),
        (lambda: humanize.precisedelta(59.999), "1 minute"),
        (lambda: humanize.precisedelta(dt.timedelta(31), suppress=["months"]), "31 days"),
        (lambda: humanize.precisedelta(3661, suppress=iter(["hours"])), "61 minutes and 1 second"),
        (lambda: humanize.precisedelta(None), "None"),
    ],
)
def test_results(call, expected: str):
    assert call() == expected


@pytest.mark.parametrize(
    ("call", "error"),
    [
        (lambda: humanize.naturalsize("x"), ValueError),
        (lambda: humanize.naturalsize(None), TypeError),
        (lambda: humanize.naturalsize(5000, format="%.1f %"), ValueError),
        (lambda: humanize.naturaldelta(1, minimum_unit="hours"), ValueError),
        (lambda: humanize.naturaldelta(1e20), OverflowError),
        (lambda: humanize.naturaltime(dt.timedelta.max), OverflowError),
        (lambda: humanize.precisedelta(1, minimum_unit="years", suppress=["years"]), ValueError),
        (lambda: humanize.precisedelta(1, suppress=["weeks"]), KeyError),
        (lambda: humanize.metric("5"), TypeError),
    ],
)
def test_errors(call, error: type[Exception]):
    with pytest.raises(error):
        call()


def test_rust_does_the_ordinary_work():
    now = dt.datetime.now()
    assert is_done_by_rust("intcomma", 1234, None)
    assert is_done_by_rust("naturaldelta", dt.timedelta(5), True, "seconds")
    assert is_done_by_rust("naturaltime", now, False, True, "seconds", None)
    assert is_done_by_rust("naturalday", now.date(), "%b %d")
    assert is_done_by_rust("precisedelta", 5000, "seconds", (), "%0.2f")
    humanize.activate("fr_FR")
    assert is_done_by_rust("naturaldelta", 5000, True, "seconds")


def test_each_thread_has_its_language():
    humanize.activate("de_DE")
    found = []
    thread = threading.Thread(target=lambda: found.append(humanize.naturaldelta(4000)))
    thread.start()
    thread.join()
    assert [*found, humanize.naturaldelta(4000)] == ["an hour", "eine Stunde"]


def test_signatures_and_docs():
    signature = "(value: 'NumberOrString', ndigits: 'int | None' = None) -> 'str'"
    assert str(inspect.signature(humanize.intcomma)) == signature
    assert humanize.naturalsize.__doc__.startswith("Format a number of bytes like a human-readable filesize")
    assert humanize.precisedelta.__module__ == "oxiport_humanize.time"


def test_replaced_functions_are_used(monkeypatch: pytest.MonkeyPatch):
    time = module("time")
    with monkeypatch.context() as patch:
        patch.setattr(time, "intcomma", lambda value: f"<{value}>")
        assert humanize.naturaldelta(dt.timedelta(365 * 1234)) == "<1234> years"
        assert not is_done_by_rust("intcomma", 1234, None)
    assert is_done_by_rust("intcomma", 1234, None)
    with monkeypatch.context() as patch:
        patch.setattr(time, "_now", lambda: dt.datetime(2020, 1, 1))
        assert humanize.naturaltime(dt.datetime(2019, 12, 31)) == "a day ago"


def test_changed_tables_are_used(monkeypatch: pytest.MonkeyPatch):
    i18n, number, filesize = module("i18n"), module("number"), module("filesize")
    monkeypatch.setitem(i18n._THOUSANDS_SEPARATOR, None, "'")
    monkeypatch.setitem(i18n._DECIMAL_SEPARATOR, None, "·")
    assert humanize.intcomma(1234567.5) == "1'234'567·5"
    assert humanize.intword(1500000) == "1·5 million"
    monkeypatch.setitem(filesize.suffixes, "decimal", ("KB", *filesize.suffixes["decimal"][1:]))
    assert humanize.naturalsize(3000) == "3.0 KB"
    monkeypatch.setattr(number, "powers", [10**x for x in (2, 6, 9, 12, 15, 18, 21, 24, 27, 30, 33, 100)])
    assert humanize.intword(500) == "5·0 thousand"


def test_translations_added_by_a_program():
    class Shouting(gettext.NullTranslations):
        def gettext(self, message: str) -> str:
            return message.upper()

    plain = module("i18n")._TRANSLATIONS[None]
    plain.add_fallback(Shouting())
    try:
        assert humanize.naturaldelta(0) == "A MOMENT"
    finally:
        plain._fallback = None
    assert humanize.naturaldelta(0) == "a moment"


def test_translation_object_of_a_program(monkeypatch: pytest.MonkeyPatch):
    class Recursive(gettext.NullTranslations):
        asked: list[str] = []

        def gettext(self, message: str) -> str:
            self.asked.append(message)
            return humanize.naturaldelta(1)

        def ngettext(self, one: str, many: str, count: int) -> str:
            self.asked.append(one)
            return "%i jours"

    monkeypatch.setitem(module("i18n")._TRANSLATIONS, "xx", Recursive())
    monkeypatch.setattr(module("i18n")._CURRENT, "locale", "xx", raising=False)
    assert humanize.naturaldelta(dt.timedelta(3)) == "3 jours"
    assert Recursive.asked == ["%d day"]
    with pytest.raises(RecursionError):
        humanize.naturaldelta(1)


def test_translation_file_of_a_program(tmp_path: Path):
    folder = tmp_path / "xx" / "LC_MESSAGES"
    folder.mkdir(parents=True)
    messages = {"": "Content-Type: text/plain; charset=UTF-8\n", "%s ago": "since %s", "five": "V", "a moment": "%"}
    keys = b"".join(key.encode() + b"\0" for key in messages)
    texts = b"".join(text.encode() + b"\0" for text in messages.values())
    start = 28 + 16 * len(messages)
    table = {keys: start, texts: start + len(keys)}
    index = b""
    for words, block in [(messages, keys), (messages.values(), texts)]:
        place = table[block]
        for word in words:
            index += struct.pack("<2I", len(word), place)
            place += len(word) + 1
    header = struct.pack("<7I", 0x950412DE, 0, len(messages), 28, 28 + 8 * len(messages), 0, 0)
    (folder / "humanize.mo").write_bytes(header + index + keys + texts)
    humanize.activate("xx", tmp_path)
    assert is_done_by_rust("naturaldelta", 7, True, "seconds")
    assert [humanize.naturaltime(7), humanize.apnumber(5), humanize.apnumber(6)] == ["since 7 seconds", "V", "six"]
    assert [humanize.naturaldelta(0), humanize.naturaltime(0), humanize.ordinal(2)] == ["%", "now", "2nd"]


def test_missing_table_entries(monkeypatch: pytest.MonkeyPatch):
    powers = module("number").powers
    powers[1] = 10**7
    try:
        assert humanize.intword(999999) == "1000.0 thousand"
    finally:
        powers[1] = 10**6
    monkeypatch.delitem(module("filesize").suffixes, "decimal")
    with pytest.raises(KeyError):
        humanize.naturalsize(5)


def test_time_zones_are_asked_once():
    class Zone(dt.tzinfo):
        calls = 0

        def utcoffset(self, moment: dt.datetime | None) -> dt.timedelta:
            type(self).calls += 1
            return dt.timedelta(0)

    class Moment(dt.datetime):
        pass

    moment = dt.datetime(2020, 1, 1, tzinfo=Zone())
    assert humanize.naturaltime(moment, when=Moment(2021, 7, 15)) == "1 year, 6 months ago"
    assert Zone.calls == 1


def test_datetime_is_loaded_when_needed():
    code = "import sys, oxiport_humanize as h; h.intcomma(5); print('datetime' in sys.modules, h.naturaldelta(5))"
    assert subprocess.check_output([sys.executable, "-c", code]).split() == [b"False", b"5", b"seconds"]


def test_stopped_clock():
    with freeze_time("2020-02-02 12:00"):
        assert humanize.naturaltime(dt.datetime(2020, 2, 2, 11)) == "an hour ago"
        assert humanize.naturalday(dt.date(2020, 2, 3)) == "tomorrow"
        assert humanize.naturaldate(dt.date(2019, 2, 2)) == "Feb 02 2019"
