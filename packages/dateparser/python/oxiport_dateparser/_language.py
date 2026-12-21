import json
from typing import Any

from oxiport_dateparser.languages.dictionary import NormalizedDictionary
from oxiport_dateparser.languages.locale import (
    Locale,
    _parse_bool,
    _relative_pattern_text,
    _simplification_text,
)


def describe(locale: Locale) -> dict[str, Any]:
    """Return the data that `LanguageData` in the Rust core reads."""
    dictionary = NormalizedDictionary(locale.info)
    no_word_spacing = _parse_bool(locale.info.get("no_word_spacing", False))
    data: dict[str, Any] = {
        "shortname": locale.shortname,
        "date_order": locale.info.get("date_order"),
        "words": {
            "entries": list(dictionary._dictionary.items()),
            "meanings": list(dictionary._meanings.items()),
            "months": list(dictionary._month_translations),
            "conflicts": list(dictionary._weekday_month_conflicts.items()),
            "relative": list(dictionary._relative_strings),
            "no_word_spacing": bool(dictionary._no_word_spacing),
        },
        "simplifications": [
            (_simplification_text(pattern, no_word_spacing), replacement)
            for item in locale._generate_simplifications(normalize=True)
            for pattern, replacement in list(item.items())[:1]
        ],
        "relative": [
            (_relative_pattern_text(value, normalize=True), key)
            for key, value in locale.info.get("relative-type-regex", {}).items()
        ],
        "russian": locale.info.get("name") == "ru",
        "translates_letters": bool(locale._translates_letters),
    }
    data["letters"] = "".join(sorted(set(json.dumps(data, ensure_ascii=False))))
    return data
