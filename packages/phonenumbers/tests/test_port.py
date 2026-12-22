"""Tests for what the port adds to the original."""

from __future__ import annotations

import copy
import doctest
import importlib
import inspect
import pickle
import subprocess
import sys
import threading
from importlib.metadata import version

import pytest

import oxiport_phonenumbers as phonenumbers
from oxiport_phonenumbers import _core, _plain, carrier, geocoder, timezone

NUMBER = phonenumbers.PhoneNumber(country_code=1, national_number=6502530000)
TEXT = "Call 650-253-0000 or +44 20 7031 3000 x12, not on 3/10/2011."

ONLY_RUST = """
import oxiport_phonenumbers as p
from oxiport_phonenumbers import _core, carrier, geocoder, timezone
def only_rust(function):
    def call(*args):
        result = function(*args)
        assert result is not NotImplemented, (function, args)
        return result
    return call
for name in p.__all__ + geocoder.__all__ + carrier.__all__ + timezone.__all__:
    if hasattr(_core, name):
        setattr(_core, name, only_rust(getattr(_core, name)))
"""

SUBINTERPRETER = """
import sys
try:
    import _interpreters as interpreters
except ImportError:
    import _xxsubinterpreters as interpreters

code = '''if True:
    import oxiport_phonenumbers as p
    from oxiport_phonenumbers import carrier, geocoder, timezone
    for text in ("+16502530000", "+442083661177", "+447912345678", "+41446681800"):
        n = p.parse(text)
        print(n, p.is_valid_number(n), p.number_type(n), p.format_number(n, p.PhoneNumberFormat.NATIONAL))
        print(ascii(geocoder.description_for_number(n, "de")), carrier.name_for_number(n, "en"))
        print(timezone.time_zones_for_number(n), p.is_number_match(n, text))
    print([m.raw_string for m in p.PhoneNumberMatcher("Call 650-253-0000 or +44 20 7031 3000", "US")])
    print(p.is_emergency_number("112", "DE"), p.__version__, p.__oxiport_version__, flush=True)
'''
STEPS
"""
CREATE = {
    "isolated": "interpreters.run_string(interpreters.create(), code)",
    "shared": """
try:
    other = interpreters.create("legacy")
except TypeError:
    other = interpreters.create(isolated=False) if sys.version_info >= (3, 10) else interpreters.create()
interpreters.run_string(other, code)
""",
}


def run(code: str) -> str:
    result = subprocess.run([sys.executable, "-c", code], capture_output=True, text=True, check=True)
    return result.stdout.strip()


def test_version():
    assert phonenumbers.__version__ == "9.0.46"
    assert phonenumbers.__oxiport_version__ == version("oxiport-phonenumbers")


@pytest.mark.parametrize(
    ("expression", "expected"),
    [
        ("p.parse('+1 (650) 253-0000 ext. 5')", "Country Code: 1 National Number: 6502530000 Extension: 5"),
        ("p.parse('07031 3000 00', 'GB', True).raw_input", "07031 3000 00"),
        ("p.parse('tel:253-0000;phone-context=+1-650').national_number", "6502530000"),
        ("p.is_valid_number(n), p.is_possible_number(n), p.number_type(n)", "True True 2"),
        ("[p.format_number(n, style) for style in (0, 2)]", "['+16502530000', '(650) 253-0000']"),
        ("p.format_out_of_country_calling_number(n, 'DE')", "00 1 650-253-0000"),
        ("p.is_number_match('+16502530000', '(650) 253-0000')", "3"),
        ("p.is_emergency_number('112', 'DE'), p.expected_cost_for_region(p.parse('112', 'DE'), 'DE')", "True 0"),
        ("geocoder.description_for_number(n, 'en')", "Mountain View, CA"),
        ("carrier.name_for_number(p.parse('+447912345678'), 'en')", "O2"),
        ("timezone.time_zones_for_number(n)", "('America/Los_Angeles',)"),
    ],
)
def test_ordinary_input_stays_in_rust(expression: str, expected: str):
    assert run(f"{ONLY_RUST}n = p.parse('+16502530000')\nprint({expression})") == expected


def test_import_leaves_the_tables_packed():
    code = """
import sys, oxiport_phonenumbers
from oxiport_phonenumbers import carrier, geocoder, timezone
print("GEOCODE_DATA" in vars(geocoder), "CARRIER_DATA" in vars(carrier), "TIMEZONE_DATA" in vars(timezone))
print("phonenumbers" in sys.modules)
"""
    assert run(code).split() == ["False"] * 4


def test_unusual_arguments_reach_the_original_code():
    class Text(str):
        pass

    assert phonenumbers.parse(Text("+16502530000")) == NUMBER
    assert phonenumbers.parse("6502530000", "US", 1).raw_input == "6502530000"
    into = phonenumbers.FrozenPhoneNumber(NUMBER)
    assert phonenumbers.format_number(into, phonenumbers.PhoneNumberFormat.E164) == "+16502530000"
    with pytest.raises(phonenumbers.NumberParseException) as caught:
        phonenumbers.parse(None)
    assert caught.value.error_type == phonenumbers.NumberParseException.NOT_A_NUMBER
    with pytest.raises(AttributeError, match="country_code"):
        phonenumbers.is_valid_short_number("112")


def test_changed_data_is_used(monkeypatch):
    assert geocoder.description_for_number(NUMBER, "en") == "Mountain View, CA"
    monkeypatch.setitem(geocoder.GEOCODE_DATA, "1650253", {"en": "Here"})
    assert geocoder.description_for_number(NUMBER, "en") == "Here"
    monkeypatch.setattr(timezone, "TIMEZONE_DATA", {"1": ("Etc/UTC",)})
    assert timezone.time_zones_for_number(NUMBER) == ("Etc/UTC",)
    monkeypatch.setattr(carrier, "CARRIER_DATA", {"44": {"en": "Someone"}})
    assert carrier.name_for_number(phonenumbers.parse("+447912345678"), "en") == "Someone"
    monkeypatch.setitem(geocoder.LOCALE_DATA["GB"], "en", "Britain")
    assert geocoder.country_name_for_number(phonenumbers.parse("+442070313000"), "en") == "Britain"


def test_matcher():
    matcher = phonenumbers.PhoneNumberMatcher(TEXT, "US")
    assert [(match.start, match.raw_string) for match in matcher] == [(5, "650-253-0000"), (21, "+44 20 7031 3000 x12")]
    matcher = phonenumbers.PhoneNumberMatcher(TEXT, "US")
    assert matcher.has_next()
    matcher.text = "Nothing here"
    matcher.next()
    assert not matcher.has_next()


def test_matcher_in_use_can_be_copied():
    matcher = phonenumbers.PhoneNumberMatcher(TEXT, "US")
    assert matcher.has_next()
    for other in (copy.copy(matcher), copy.deepcopy(matcher), pickle.loads(pickle.dumps(matcher))):
        assert [match.start for match in other] == [5, 21]


def test_matcher_with_huge_limits():
    assert len(list(phonenumbers.PhoneNumberMatcher(TEXT, "US", max_tries=10**20))) == 2
    assert not list(phonenumbers.PhoneNumberMatcher(TEXT, "US", min_candidate_length=10**20))


def test_metadata_registered_later():
    script = """
import oxiport_phonenumbers as p
number = p.parse("+16502530000")
print(p.is_valid_number(number))
del p.PhoneMetadata._region_metadata["US"]
digits = p.PhoneNumberDesc(national_number_pattern="9[0-9]{9}", possible_length=(10,))
p.PhoneMetadata("US", country_code=1, general_desc=digits)
print(p.is_valid_number(number))
"""
    assert run(script).split() == ["True", "False"]


def test_long_texts():
    numbers = list(phonenumbers.PhoneNumberMatcher("a 650-253-0000 b\n" * 5000, "US"))
    assert len(numbers) == 5000
    assert not list(phonenumbers.PhoneNumberMatcher("(" * 100_000, "US"))
    assert not list(phonenumbers.PhoneNumberMatcher("1 " * 100_000, "US", max_tries=1000))
    with pytest.raises(phonenumbers.NumberParseException):
        phonenumbers.parse("1" * 1_000_000, "US")


def test_objects_can_be_copied_and_pickled():
    match = next(iter(phonenumbers.PhoneNumberMatcher(TEXT, "US")))
    assert pickle.loads(pickle.dumps(match)) == match
    assert copy.deepcopy(NUMBER) == NUMBER
    assert pickle.loads(pickle.dumps(phonenumbers.parse)) is phonenumbers.parse


def test_signatures():
    expected = "(number, region=None, keep_raw_input=False, numobj=None, _check_region=True)"
    assert str(inspect.signature(phonenumbers.parse)) == expected
    assert phonenumbers.parse(number="650 253 0000", region="US", keep_raw_input=False) == NUMBER


def test_threads():
    failures = []

    def work():
        for area in range(200, 700):
            number = phonenumbers.parse(f"+1{area}2530000")
            if number.national_number != area * 10**7 + 2530000:
                failures.append(number)
            geocoder.description_for_number(number, "en")
            phonenumbers.format_number(number, phonenumbers.PhoneNumberFormat.INTERNATIONAL)

    threads = [threading.Thread(target=work) for _ in range(8)]
    for thread in threads:
        thread.start()
    for thread in threads:
        thread.join()
    assert not failures


@pytest.mark.parametrize("name", ["geocode_data", "carrier_data", "timezone_data", "locale_data"])
def test_plain_tables(name: str):
    ours, expected = getattr(_plain, name)(), getattr(_core, name)()
    assert ours == expected
    assert list(ours) == list(expected)
    assert {type(value) for value in ours.values()} == {type(value) for value in expected.values()}


@pytest.mark.parametrize("kind", CREATE)
@pytest.mark.parametrize("is_first", [True, False])
def test_subinterpreters(kind: str, is_first: bool):
    here, inside = "exec(code)", CREATE[kind]
    steps = [inside, here, inside] if is_first else [here, inside, here]
    output = run(SUBINTERPRETER.replace("STEPS", "\nprint('---', flush=True)\n".join(steps)))
    first, second, third = output.split("---")
    assert first.strip()
    assert first.strip() == second.strip() == third.strip()


@pytest.mark.parametrize("name", ["", ".util", ".re_util", ".unicode_util", ".geocoder", ".carrier", ".timezone"])
def test_examples_in_docstrings(monkeypatch, name: str):
    for part in ("", ".geocoder", ".carrier", ".timezone", ".util"):
        module = importlib.import_module(f"oxiport_phonenumbers{part}")
        monkeypatch.setitem(sys.modules, f"phonenumbers{part}", module)
    assert doctest.testmod(importlib.import_module(f"oxiport_phonenumbers{name}")).failed == 0
