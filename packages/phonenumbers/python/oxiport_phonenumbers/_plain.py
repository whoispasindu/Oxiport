"""Stands in for the Rust core in subinterpreters, which cannot load it. The original Python code does all the work there."""

from functools import lru_cache
from importlib.metadata import version
from pathlib import Path
from struct import unpack_from

_NO_LANGUAGE = 0xFF

__version__ = version("oxiport-phonenumbers")


def _leave_to_python(*args):
    return NotImplemented


def __getattr__(name):
    if name.startswith("__"):
        raise AttributeError(name)
    return _leave_to_python


class Finder:
    """Finds nothing itself."""

    @staticmethod
    def new(text):
        return None


def _numbers(section, kind="I", size=4):
    return unpack_from("<%d%s" % (len(section) // size, kind), section)


def _slices(section):
    ends = [0]
    while len(ends) * 4 + ends[-1] != len(section):
        ends += unpack_from("<I", section, len(ends) * 4)
    texts = section[len(ends) * 4:]
    return [texts[start:end] for start, end in zip(ends, ends[1:])]


def _texts(section):
    return [text.decode() for text in _slices(section)]


def _sections(name, count):
    table = (Path(__file__).parent / "tables" / name).read_bytes()
    start = count * 4
    for size in unpack_from("<%dI" % count, table):
        yield table[start:start + size]
        start += size


def _prefixes(name, make):
    prefixes, entries, items, languages, strings = _sections(name, 5)
    languages, strings = _texts(languages), _texts(strings)
    items = [[(item & _NO_LANGUAGE, strings[item >> 8]) for item in _numbers(item)] for item in _slices(items)]
    pairs = zip(_numbers(prefixes), _numbers(entries, "H", 2))
    return {str(prefix): make(items[entry], languages) for prefix, entry in pairs}


def _names(items, languages):
    return {languages[language]: text for language, text in items}


def _zones(items, languages):
    return tuple(zone for _, zone in items)


@lru_cache(maxsize=None)
def geocode_data():
    return _prefixes("geocoder.bin", _names)


@lru_cache(maxsize=None)
def carrier_data():
    return _prefixes("carrier.bin", _names)


@lru_cache(maxsize=None)
def timezone_data():
    return _prefixes("timezone.bin", _zones)


@lru_cache(maxsize=None)
def locale_data():
    regions, languages, numbers, strings = _sections("names.bin", 4)
    languages, strings = _texts(languages), _texts(strings)
    names = iter(_numbers(numbers, "H", 2))
    return {region: {language: strings[next(names)] for language in languages} for region in _texts(regions)}
