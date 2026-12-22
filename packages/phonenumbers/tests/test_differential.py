"""Compares the port with the original on random numbers and texts."""

from __future__ import annotations

import importlib
import random
from collections.abc import Callable
from typing import Any

import pytest

import oxiport_phonenumbers as port

original = pytest.importorskip("phonenumbers")

MODULES = {
    name: [importlib.import_module(f"{package}.{name}") for package in ("phonenumbers", "oxiport_phonenumbers")]
    for name in ("geocoder", "carrier", "timezone")
}
REGIONS = [*sorted(original.SUPPORTED_REGIONS), "ZZ", "001", "us", "", "XX"]
OF_NUMBER = [
    *("is_valid_number", "number_type", "region_code_for_number", "is_possible_number", "is_number_geographical"),
    *("is_possible_number_with_reason", "can_be_internationally_dialled", "national_significant_number"),
    *("length_of_geographical_area_code", "is_valid_short_number", "expected_cost", "is_carrier_specific"),
]
OF_NUMBER_AND_REGION = [
    *("is_valid_number_for_region", "format_out_of_country_calling_number", "format_in_original_format"),
    *("format_out_of_country_keeping_alpha_chars", "is_valid_short_number_for_region", "expected_cost_for_region"),
    *("is_possible_short_number_for_region", "is_sms_service_for_region", "is_carrier_specific_for_region"),
]
OF_TEXT = ["is_alpha_number", "normalize_digits_only", "convert_alpha_characters_in_number"]
LANGUAGES = [("en",), ("de",), ("zh", "Hant", "TW"), ("ja",), ("fr", None, "US"), ("xx",), ("pt", "Latn")]
ODD = [
    *" -./()[]~x*+;=,#aZ\n",
    "\u2010",
    "\uff0d",
    "\xa0",
    "\xad",
    "\u200b",
    "\uff11",
    "\u0661",
    "\xb2",
    "\u0301",
    "ı",
    "ſ",
]
EXTENSIONS = [" x", " ext. ", " extensión ", "#", "~", ";ext=", ",,", " доб. ", "ｘ", " int "]
WORDS = [
    "Call ",
    "tel ",
    " or ",
    "on 3/10/2011 ",
    "2012-01-02 08:00",
    "211-227 (2003)",
    "$",
    "a",
    "é",
    "\n",
    "/",
    "x",
    "(",
]


def describe(value: Any) -> Any:
    kind = type(value).__name__
    if kind == "PhoneNumber":
        return kind, [(name, type(item).__name__, item) for name, item in vars(value).items()]
    if kind == "PhoneNumberMatch":
        return kind, value.start, value.end, value.raw_string, describe(value.number)
    if isinstance(value, (list, tuple)):
        return kind, [describe(item) for item in value]
    return kind, value


def outcome(function: Callable[..., Any], *args: Any) -> Any:
    try:
        return describe(function(*args))
    except Exception as error:
        return type(error).__name__, str(error), getattr(error, "error_type", None)


def random_digits(rng: random.Random, length: int) -> str:
    return "".join(rng.choices("0123456789", k=length))


def random_text(rng: random.Random) -> str:
    example = original.example_number_for_type(rng.choice(REGIONS[:-5]), rng.randrange(11))
    if example is None or rng.random() < 0.2:
        example = original.PhoneNumber(rng.randint(1, 999), int(random_digits(rng, rng.randint(1, 14))))
    text = original.format_number(example, rng.randrange(4))
    if rng.random() < 0.5:
        text = "".join(rng.choice("0123456789") if c.isdigit() and rng.random() < 0.15 else c for c in text)
    if rng.random() < 0.2:
        text = rng.choice(["0", "1", "00", "011", "+"]) + text.lstrip("+")
    if rng.random() < 0.15:
        text += rng.choice(EXTENSIONS) + random_digits(rng, rng.randint(0, 9))
    for _ in range(rng.choice([0, 0, 0, 1, 2])):
        place = rng.randint(0, len(text))
        text = text[:place] + rng.choice(ODD) + text[place:]
    return text


@pytest.mark.parametrize("seed", range(20))
def test_texts(seed: int):
    rng = random.Random(seed)
    for _ in range(300):
        text, region, raw = random_text(rng), rng.choice(REGIONS), rng.random() < 0.5
        assert outcome(port.parse, text, region, raw) == outcome(original.parse, text, region, raw), (text, region)
        for name in OF_TEXT:
            assert outcome(getattr(port, name), text) == outcome(getattr(original, name), text), (name, text)
        other = random_text(rng) if rng.random() < 0.5 else text[rng.randint(0, 4) :]
        expected = outcome(original.is_number_match, text, other)
        assert outcome(port.is_number_match, text, other) == expected, (text, other)


def random_numbers(rng: random.Random) -> list[Any]:
    while True:
        text, region, raw = random_text(rng), rng.choice(REGIONS), rng.random() < 0.5
        try:
            return [module.parse(text, region, raw) for module in (original, port)]
        except original.NumberParseException:
            continue


@pytest.mark.parametrize("seed", range(20))
def test_numbers(seed: int):
    rng = random.Random(seed)
    for _ in range(100):
        numbers = random_numbers(rng)
        region = rng.choice([*REGIONS, original.region_code_for_country_code(numbers[0].country_code)])
        calls = [(name, ()) for name in OF_NUMBER] + [(name, (region,)) for name in OF_NUMBER_AND_REGION]
        calls += [("format_number", (style,)) for style in range(4)]
        calls += [("is_possible_number_for_type_with_reason", (rng.randrange(11),))]
        for name, args in calls:
            results = [
                outcome(getattr(module, name), number, *args) for module, number in zip((original, port), numbers)
            ]
            assert results[0] == results[1], (name, numbers[1], args)
        for name, modules in MODULES.items():
            args = () if name == "timezone" else rng.choice(LANGUAGES)
            for function in modules[0].__all__:
                results = [
                    outcome(getattr(module, function), number, *args) for module, number in zip(modules, numbers)
                ]
                assert results[0] == results[1], (function, numbers[1], args)


@pytest.mark.parametrize("seed", range(20))
def test_finding_numbers(seed: int):
    rng = random.Random(seed)
    for _ in range(60):
        parts = [random_text(rng) if rng.random() < 0.5 else rng.choice(WORDS) for _ in range(rng.randint(1, 10))]
        args = "".join(parts), rng.choice(REGIONS), rng.randrange(4), rng.choice([65535, 65535, 2])
        results = [outcome(lambda *a, m=module: list(m.PhoneNumberMatcher(*a)), *args) for module in (original, port)]
        assert results[0] == results[1], args


@pytest.mark.parametrize(
    ("module", "name"),
    [
        ("geodata", "GEOCODE_DATA"),
        ("geodata.locale", "LOCALE_DATA"),
        ("carrierdata", "CARRIER_DATA"),
        ("tzdata", "TIMEZONE_DATA"),
    ],
)
def test_tables(module: str, name: str):
    tables = [getattr(importlib.import_module(f"{p}.{module}"), name) for p in ("phonenumbers", "oxiport_phonenumbers")]
    assert tables[0] == tables[1]
    assert list(tables[0]) == list(tables[1])
