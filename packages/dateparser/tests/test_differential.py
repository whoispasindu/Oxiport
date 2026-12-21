from __future__ import annotations

import importlib
import random
import re
from collections.abc import Callable
from contextlib import AbstractContextManager
from datetime import datetime
from types import ModuleType
from typing import Any

import dateparser
import pytest

OriginalFactory = Callable[[], AbstractContextManager[ModuleType]]

FIXED_BASE = datetime(2024, 6, 15, 14, 30, 45)
LANGUAGES = (
    "en",
    "ru",
    "es",
    "fr",
    "de",
    "ja",
    "tr",
    "pt",
    "fa",
    "it",
    "zh",
    "nl",
    "vi",
    "pl",
    "ar",
    "ko",
    "cs",
    "id",
    "uk",
    "el",
    "he",
    "th",
    "sv",
    "ro",
    "hu",
)
MONTH_KEYS = (
    "january",
    "february",
    "march",
    "april",
    "may",
    "june",
    "july",
    "august",
    "september",
    "october",
    "november",
    "december",
)
WEEKDAY_KEYS = ("monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday")
CLOCK_TIMES = ("00:00", "08:15", "14:30:59", "14:30:59.123456", "2:30 PM", "9 am", "12:00 pm", "13.20", "23:59:01")
TIMEZONES = (
    "UTC",
    "GMT",
    "EST",
    "EDT",
    "CST",
    "PST",
    "CET",
    "IST",
    "JST",
    "WIB",
    "+0200",
    "-05:00",
    "UTC+05:30",
    "GMT-4",
    "-0500 (CDT)",
)
ROMAN_YEARS = (
    "MMXXIV",
    "MCMXCIX",
    "MDCCLXXVI",
    "April MMX",
    "copyright MMV",
    "\u00a9 MCMXC",
    "15 June MMXXIV",
    "MCC",
    "MMDC",
    "MMXXI",
)
QUARTERS = ("2024 Q1", "2024-Q2", "2024Q3", "Q4 2024", "q01-2023", "2025-Q04", "  Q2 2024  ")
TIMESTAMPS = ("1700000000", "1700000000123", "1700000000123456", "1609459200", "1700000000.5", "0000000000")
PARTS_OF_DAY = (
    "today morning",
    "yesterday evening",
    "tomorrow afternoon",
    "tonight",
    "this morning at 8",
    "January 8 in the evening",
    "3 days ago early morning",
    "June 15 night",
    "2024-06-15 morning",
    "tomorrow 8 in the evening",
)
REL_NUMBERS = ("0", "1", "2", "3", "7", "12", "30", "1.5", "2,5")
DATE_ORDERS = ("DMY", "DYM", "MDY", "MYD", "YDM", "YMD")
PREFER_EDGE = ("current", "first", "last")
PREFER_FROM = ("current_period", "past", "future")
SETTING_ZONES = ("UTC", "local", "America/New_York", "Europe/Berlin", "Asia/Tokyo", "+05:30", "-04:00")
REQUIRE_CHOICES = ([], ["day"], ["month"], ["year"], ["day", "month"], ["year", "month", "day"])
SKIP_CHOICES = (["t"], ["t", "on"], ["t", "at", "de"], [])
MIX_TOKENS = (
    "t",
    "on",
    "at",
    "de",
    "in",
    "ago",
    "2024",
    "15",
    "06",
    "12",
    "30",
    "-",
    "/",
    ",",
    ".",
    "(",
    ")",
    "\u2013",
    "\u2019",
    "\xa0",
    "xyz",
)

LANG_INFO: dict[str, dict[str, Any]] = {
    lang: importlib.import_module(f"dateparser.data.date_translation_data.{lang}").info for lang in LANGUAGES
}


def _names(info: dict[str, Any], keys: tuple[str, ...]) -> list[str]:
    return [name for key in keys for name in info.get(key, ())]


def _expand_relative_pattern(pattern: str, number: str, rng: random.Random) -> str:
    text = re.sub(r"\([^)]*\\d[^)]*\)", lambda _: number, pattern)
    text = re.sub(r"\(\?:([^|)]+)[^)]*\)", lambda match: match.group(1), text)
    text = re.sub(r"(?<![\\(])([a-zA-Z])\?", lambda match: match.group(1) if rng.random() < 0.5 else "", text)
    text = re.sub(r"\\s[*+]?", " ", text)
    return re.sub(r"\\(.)", r"\1", text)


def _abs_date(rng: random.Random, lang: str) -> str:
    info = LANG_INFO[lang]
    month = rng.choice(_names(info, MONTH_KEYS))
    weekday = rng.choice(_names(info, WEEKDAY_KEYS))
    day = rng.randint(1, 31)
    year = rng.choice((2024, 2020, 1999, 24, 2025))
    sep = rng.choice((" ", ", ", " - ", "/"))
    template = rng.choice(
        (
            f"{day} {month} {year}",
            f"{weekday}{sep}{day} {month} {year}",
            f"{month} {day}{sep}{year}",
            f"{day} {month}",
            f"{year}{sep}{month}{sep}{day}",
            f"{day:02d}{rng.choice(('-', '/', '.'))}{rng.randint(1, 13):02d}{rng.choice(('-', '/', '.'))}{year}",
        )
    )
    if rng.random() < 0.35:
        template = f"{template} {rng.choice(CLOCK_TIMES)}"
    if rng.random() < 0.25:
        template = f"{template} {rng.choice(TIMEZONES)}"
    return template


def _relative_phrase(rng: random.Random, lang: str) -> str:
    info = LANG_INFO[lang]
    phrases = [item for items in info.get("relative-type", {}).values() for item in items]
    patterns = [item for items in info.get("relative-type-regex", {}).values() for item in items]
    if phrases and (not patterns or rng.random() < 0.45):
        text = rng.choice(phrases)
    elif patterns:
        text = _expand_relative_pattern(rng.choice(patterns), rng.choice(REL_NUMBERS), rng)
    else:
        return "yesterday"
    if rng.random() < 0.2:
        text = f"{text} {rng.choice(CLOCK_TIMES)}"
    if rng.random() < 0.15:
        text = f"{text} {rng.choice(TIMEZONES)}"
    return text


def _token_mix(rng: random.Random, lang: str) -> str:
    pool = MIX_TOKENS + (rng.choice(CLOCK_TIMES), rng.choice(TIMEZONES), rng.choice(ROMAN_YEARS))
    info = LANG_INFO[lang]
    words = _names(info, MONTH_KEYS + WEEKDAY_KEYS)
    if words:
        pool = (*pool, rng.choice(words))
    return " ".join(rng.choices(pool, k=rng.randint(1, 6)))


def _random_settings(rng: random.Random) -> dict[str, Any]:
    settings: dict[str, Any] = {"RELATIVE_BASE": FIXED_BASE}
    if rng.random() < 0.45:
        return settings
    if rng.random() < 0.4:
        settings["DATE_ORDER"] = rng.choice(DATE_ORDERS)
    if rng.random() < 0.3:
        settings["PREFER_LOCALE_DATE_ORDER"] = rng.choice((True, False))
    if rng.random() < 0.35:
        settings["PREFER_MONTH_OF_YEAR"] = rng.choice(PREFER_EDGE)
    if rng.random() < 0.35:
        settings["PREFER_DAY_OF_MONTH"] = rng.choice(PREFER_EDGE)
    if rng.random() < 0.4:
        settings["PREFER_DATES_FROM"] = rng.choice(PREFER_FROM)
    if rng.random() < 0.4:
        settings["TIMEZONE"] = rng.choice(SETTING_ZONES)
    if rng.random() < 0.3:
        settings["TO_TIMEZONE"] = rng.choice(SETTING_ZONES)
    if rng.random() < 0.35:
        settings["RETURN_AS_TIMEZONE_AWARE"] = rng.choice((True, False))
    if rng.random() < 0.25:
        settings["STRICT_PARSING"] = rng.choice((True, False))
    if rng.random() < 0.25:
        settings["REQUIRE_PARTS"] = list(rng.choice(REQUIRE_CHOICES))
    if rng.random() < 0.3:
        settings["RETURN_TIME_AS_PERIOD"] = rng.choice((True, False))
    if rng.random() < 0.25:
        settings["NORMALIZE"] = rng.choice((True, False))
    if rng.random() < 0.2:
        settings["SKIP_TOKENS"] = list(rng.choice(SKIP_CHOICES))
    return settings


def _make_cases(seed: int) -> list[tuple[list[str] | None, str, dict[str, Any]]]:
    rng = random.Random(seed)
    cases: list[tuple[list[str] | None, str, dict[str, Any]]] = []
    for lang in LANGUAGES:
        cases.append(([lang], _abs_date(rng, lang), _random_settings(rng)))
        cases.append(([lang], _abs_date(rng, lang), {"RELATIVE_BASE": FIXED_BASE}))
        cases.append(([lang], _relative_phrase(rng, lang), _random_settings(rng)))
    for _ in range(45):
        lang = rng.choice(LANGUAGES)
        cases.append(([lang], _abs_date(rng, lang), _random_settings(rng)))
        cases.append(([lang], _relative_phrase(rng, lang), _random_settings(rng)))
    for _ in range(20):
        cases.append((["en"], rng.choice(CLOCK_TIMES), _random_settings(rng)))
        cases.append((["en"], f"15 June 2024 {rng.choice(CLOCK_TIMES)} {rng.choice(TIMEZONES)}", _random_settings(rng)))
    for _ in range(15):
        cases.append((["en"], rng.choice(ROMAN_YEARS), _random_settings(rng)))
        cases.append((["en"], rng.choice(QUARTERS), _random_settings(rng)))
        cases.append((["en"], rng.choice(TIMESTAMPS), _random_settings(rng)))
        cases.append((["en"], rng.choice(PARTS_OF_DAY), _random_settings(rng)))
    for _ in range(25):
        lang = rng.choice(LANGUAGES)
        cases.append(([lang], _token_mix(rng, lang), _random_settings(rng)))
    for _ in range(8):
        lang = rng.choice(("en", "fr", "ru", "zh"))
        text = _abs_date(rng, lang) if rng.random() < 0.7 else rng.choice(QUARTERS + TIMESTAMPS)
        cases.append((None, text, {"RELATIVE_BASE": FIXED_BASE}))
    return cases


def _normalize_date_obj(dt: Any) -> Any:
    if dt is None:
        return None
    offset = dt.utcoffset() if dt.tzinfo is not None else None
    return (dt.replace(tzinfo=None), type(dt).__name__, offset, repr(dt.tzinfo))


def _run_case(module: ModuleType, langs: list[str] | None, text: str, settings: dict[str, Any]) -> tuple[Any, ...]:
    try:
        data = module.DateDataParser(languages=langs, settings=settings).get_date_data(text)
    except Exception as exc:
        return ("error", type(exc).__name__, str(exc))
    pod = data.part_of_day
    return (
        "ok",
        _normalize_date_obj(data["date_obj"]),
        data["period"],
        data["locale"],
        data["parts"],
        None if pod is None else (type(pod).__name__, pod.value),
    )


@pytest.mark.parametrize("seed", [101, 202, 303])
def test_differential_get_date_data(original: OriginalFactory, seed: int) -> None:
    cases = _make_cases(seed)
    with original() as orig:
        orig_results = [_run_case(orig, langs, text, settings) for langs, text, settings in cases]
    port_results = [_run_case(dateparser, langs, text, settings) for langs, text, settings in cases]
    for index, (case, port_res, orig_res) in enumerate(zip(cases, port_results, orig_results, strict=True)):
        assert port_res == orig_res, f"seed={seed} case={index} {case!r}\nport={port_res!r}\norig={orig_res!r}"
