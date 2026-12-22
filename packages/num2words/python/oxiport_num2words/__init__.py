# Copyright (c) 2003, Taro Ogawa.  All Rights Reserved.
# Copyright (c) 2013, Savoir-faire Linux inc.  All Rights Reserved.

# This library is free software; you can redistribute it and/or
# modify it under the terms of the GNU Lesser General Public
# License as published by the Free Software Foundation; either
# version 2.1 of the License, or (at your option) any later version.
# This library is distributed in the hope that it will be useful,
# but WITHOUT ANY WARRANTY; without even the implied warranty of
# MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the GNU
# Lesser General Public License for more details.
# You should have received a copy of the GNU Lesser General Public
# License along with this library; if not, write to the Free Software
# Foundation, Inc., 51 Franklin Street, Fifth Floor, Boston,
# MA 02110-1301 USA

# Changed for Oxiport in 2026: languages are loaded when they are first used.

"""Rust-powered drop-in replacement for num2words"""

from __future__ import annotations

from importlib import import_module

__version__ = __upstream_version__ = "0.5.14"
__oxiport_version__ = "0.2.1"

_LANGUAGES = {
    "am": "AM",
    "ar": "AR",
    "az": "AZ",
    "be": "BE",
    "bn": "BN",
    "ca": "CA",
    "ce": "CE",
    "cs": "CS",
    "cy": "CY",
    "en": "EN",
    "en_IN": "EN_IN",
    "en_NG": "EN_NG",
    "fa": "FA",
    "fr": "FR",
    "fr_CH": "FR_CH",
    "fr_BE": "FR_BE",
    "fr_DZ": "FR_DZ",
    "de": "DE",
    "fi": "FI",
    "eo": "EO",
    "es": "ES",
    "es_CO": "ES_CO",
    "es_CR": "ES_CR",
    "es_GT": "ES_GT",
    "es_NI": "ES_NI",
    "es_VE": "ES_VE",
    "id": "ID",
    "ja": "JA",
    "kn": "KN",
    "ko": "KO",
    "kz": "KZ",
    "lt": "LT",
    "lv": "LV",
    "pl": "PL",
    "ro": "RO",
    "ru": "RU",
    "sk": "SK",
    "sl": "SL",
    "sr": "SR",
    "sv": "SV",
    "no": "NO",
    "da": "DA",
    "pt": "PT",
    "pt_BR": "PT_BR",
    "he": "HE",
    "it": "IT",
    "vi": "VI",
    "tg": "TG",
    "th": "TH",
    "tr": "TR",
    "nl": "NL",
    "uk": "UK",
    "te": "TE",
    "tet": "TET",
    "hu": "HU",
    "is": "IS",
}
_SUBMODULES = ("base", "compat", "currency", "utils", *(f"lang_{name}" for name in ("EU", *_LANGUAGES.values())))
_converters = {}

CONVERTES_TYPES = ["cardinal", "ordinal", "ordinal_num", "year", "currency"]

__all__ = ["CONVERTER_CLASSES", "CONVERTES_TYPES", "num2words", *_SUBMODULES]


def _converter(lang):
    if lang not in _converters:
        name = _LANGUAGES[lang]
        module = import_module(f"{__name__}.lang_{name}")
        _converters.setdefault(lang, getattr(module, f"Num2Word_{name}")())
    return _converters[lang]


def __getattr__(name):
    if name == "CONVERTER_CLASSES":
        return globals().setdefault(name, {lang: _converter(lang) for lang in _LANGUAGES})
    if name in _SUBMODULES:
        return import_module(f"{__name__}.{name}")
    raise AttributeError(f"module {__name__!r} has no attribute {name!r}")


def __dir__():
    return sorted({*globals(), *__all__})


def num2words(number, ordinal=False, lang="en", to="cardinal", **kwargs):
    """Write a number in words."""
    converters = globals().get("CONVERTER_CLASSES")
    known = _LANGUAGES if converters is None else converters
    if lang not in known:
        lang = lang[:2]
    if lang not in known:
        raise NotImplementedError()
    converter = _converter(lang) if converters is None else converters[lang]

    if isinstance(number, str):
        number = converter.str_to_number(number)

    if ordinal:
        to = "ordinal"

    if to not in CONVERTES_TYPES:
        raise NotImplementedError()

    return getattr(converter, f"to_{to}")(number, **kwargs)
