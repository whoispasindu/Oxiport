"""Programs that change the library, or look inside it, get what the original gives them."""

from __future__ import annotations

import importlib.util
import subprocess
import sys

import pytest

START = """
import copy, functools, importlib, inspect, pickle, re, sys, unittest.mock as mock
import {name} as p
from {name} import phonenumberutil as util, phonenumbermatcher as matcher
Data = p.PhoneMetadata
us, sg, ru = p.parse("+16502530000"), p.parse("+6570001234"), p.parse("+79161234567")
german = "030 12 34 56 78"
def show(call, *args, **kwargs):
    try:
        print(ascii(call(*args, **kwargs)))
    except Exception as error:
        print(type(error).__name__, error, repr(error.__context__))
def search(text="650-253-0000", region="US", **options):
    return [str(match) for match in p.PhoneNumberMatcher(text, region, **options)]
def all_results():
    show(p.format_number, us, 2)
    show(p.format_number, ru, 2)
    show(p.is_valid_number, sg)
    show(p.region_code_for_number, ru)
    show(p.parse, "6502530000", "US")
    show(search)
    show(search, german, "DE", leniency=3)
all_results()
"""

CHANGES = {
    "method": "p.PhoneNumber.valid = p.is_valid_number; show(us.valid)",
    "attributes": """
p.parse.note = 1
for f in (p.parse, p.format_number, p.is_valid_short_number):
    print(f.__name__, f.__qualname__, f.__defaults__, f.__doc__, inspect.signature(f), type(f), vars(f))
    print(f.__module__.partition(".")[2], f.__code__.co_varnames[:f.__code__.co_argcount], inspect.isfunction(f))
print(inspect.getsource(p.parse).splitlines()[0])""",
    "autospec": """
with mock.patch.object(p, "parse", autospec=True):
    show(p.parse)
show(p.parse, "+16502530000")""",
    "wrong arguments": """
show(p.parse)
show(p.format_number, us)
show(p.parse, "1", nothing=1)
show(p.is_valid_number, 1, 2)""",
    "format inserted": r"""
new = p.NumberFormat(pattern=r"(\d{3})(\d{3})(\d{4})", format=r"\1.\2.\3")
Data.metadata_for_region("US").number_format.insert(0, new)
all_results()
Data.metadata_for_region("US").number_format.pop(0)
all_results()""",
    "leading digits changed": """
for one in Data.metadata_for_region("US").number_format:
    one.leading_digits_pattern[:] = ["9"]
all_results()""",
    "metadata unlocked": """
for name in ("mobile", "general_desc"):
    desc = getattr(Data.metadata_for_region("SG"), name)
    desc._mutable = True
    desc.national_number_pattern = "8[0-9]{7}"
    all_results()
us_data = Data.metadata_for_region("US")
us_data._mutable = True
us_data.number_format = []
all_results()""",
    "metadata replaced": """
Data._region_metadata["SG"] = Data.metadata_for_region("US")
all_results()
Data._region_metadata.pop("SG")
show(p.is_valid_number, us)
Data._region_metadata = {}
show(p.is_valid_number, us)""",
    "loader replaced": """
def load(code):
    print("loading", code)
    Data._region_metadata[code] = Data.metadata_for_region("US")
Data._region_available["SG"] = load
all_results()
Data.register_region_loader("RU", load)
all_results()""",
    "metadata registered": """
del Data._region_metadata["US"]
Data("US", country_code=1, general_desc=p.PhoneNumberDesc(national_number_pattern="9[0-9]{9}", possible_length=(10,)))
all_results()""",
    "country codes": """
p.COUNTRY_CODE_TO_REGION_CODE[7] = ("KZ", "RU")
all_results()
del p.COUNTRY_CODE_TO_REGION_CODE[7]; p.COUNTRY_CODE_TO_REGION_CODE[999] = ("US",)
all_results()
show(p.parse, "+9996502530000")
p.COUNTRY_CODE_TO_REGION_CODE[1] = ["CA", "US"]
all_results()""",
    "regions": """
p.SUPPORTED_REGIONS.discard("US"); p.SUPPORTED_REGIONS.add("QQ")
all_results()
show(p.parse, "6502530000", "QQ")""",
    "matcher copied": """
found = p.PhoneNumberMatcher("650-253-0000 or +44 20 7031 3000", "US")
show(found.has_next)
for other in (copy.deepcopy(found), pickle.loads(pickle.dumps(found)), copy.copy(found)):
    print(list(map(str, other)))""",
    "huge limits": """
show(search, max_tries=10**20); show(search, min_candidate_length=10**20)
found = p.PhoneNumberMatcher("650-253-0000", "US")
found._search_index = -5
show(lambda: list(map(str, found)))""",
    "alternate formats": """
matcher._ALT_NUMBER_FORMATS[49].clear()
all_results()
matcher._ALT_NUMBER_FORMATS.pop(49)
all_results()
with mock.patch.object(matcher, "_ALT_NUMBER_FORMATS", {}):
    all_results()""",
    "internals patched": """
all_names = [(util, "_MAX_INPUT_STRING_LENGTH", 3), (util, "region_code_for_number", lambda number: "GB"),
             (util, "_NANPA_REGIONS", set()), (util, "_is_viable_phone_number", lambda number: False),
             (matcher, "_PATTERN", re.compile("x")),
             (util, "_VALID_PHONE_NUMBER_PATTERN", re.compile("x")), (matcher, "PhoneNumberMatch", lambda *a: a),
             (Data, "metadata_for_region", classmethod(lambda kls, code, default=None: None))]
for owner, name, value in all_names:
    with mock.patch.object(owner, name, value):
        all_results()
    all_results()""",
    "classes patched": """
def number(self, *args, **kwargs):
    raise RuntimeError("no numbers")
with mock.patch.object(p.PhoneNumber, "__init__", number):
    all_results()
all_results()
with mock.patch.object(p.PhoneNumberMatcher, "_extract_match", lambda self, text, start: None):
    all_results()
one = p.PhoneNumberMatcher("650-253-0000", "US")
one._parse_and_verify = lambda *args: None
show(lambda: list(one))""",
    "names": """
from {name} import carrier, data, geocoder, geodata, timezone
from {name}.geodata import data3, locale
print(type(util._EXTN_PATTERN), re.sub(util._EXTN_PATTERN, "", "123 ext. 4"))
print(copy.copy(matcher._PATTERN) == matcher._PATTERN)
for module in (util, matcher, geocoder, carrier, timezone, data, geodata, locale, data3):
    names = [name for name in dir(module) if not name.startswith("_") or name.startswith(("_ALT", "_EXTN", "_VALID"))]
    print([name for name in names if not name.startswith("region_")])
print(len(data3.data), list(data3.data.items())[0], data.PHONE_ALT_FORMAT_49)
print(data.alt_format_49.__name__.partition(".")[2])
print(p.__version__, sorted(p.__all__))""",
    "places replaced": """
from {name} import geodata
geodata.GEOCODE_DATA = {{"1": {{"en": "MINE"}}}}
from {name} import geocoder
show(geocoder.description_for_number, us, "en")
class Other(dict):
    def __contains__(self, key):
        return key == "16"
    def __getitem__(self, key):
        return {{"en": "Other"}}
geocoder.GEOCODE_DATA = Other()
show(geocoder.description_for_number, us, "en")
show(geocoder.country_name_for_number, us, "en")
with mock.patch.object(geocoder, "_region_display_name", lambda *args: "Nowhere"):
    show(geocoder.country_name_for_number, us, "en")
show(geocoder.country_name_for_number, us, "en")""",
    "exceptions": """
def handled(text, region=None):
    try:
        1 / 0
    except ZeroDivisionError:
        p.parse(text, region)
for text in ("", "+999123", "+1", "abc", "1" * 300, "+800 1", "+12", "650"):
    show(p.parse, text); show(p.parse, text, "US"); show(handled, text, "US")
    show(p.is_possible_number_string, text, "US")""",
    "reloaded": """
importlib.reload(util)
all_results()
with mock.patch.object(util, "_MAX_INPUT_STRING_LENGTH", 3):
    all_results()""",
}


def run(name: str, code: str) -> str:
    script = (START + code).replace("{name}", name).replace("{{", "{").replace("}}", "}")
    result = subprocess.run([sys.executable, "-c", script], capture_output=True, text=True)
    assert not result.stderr, result.stderr
    return result.stdout.replace("oxiport_", "")


@pytest.mark.skipif(not importlib.util.find_spec("phonenumbers"), reason="the original is not installed")
@pytest.mark.parametrize("change", CHANGES)
def test_change(change: str):
    expected = run("phonenumbers", CHANGES[change])
    assert expected
    assert run("oxiport_phonenumbers", CHANGES[change]) == expected
