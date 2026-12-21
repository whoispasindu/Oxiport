"""Plain timezone data for the Rust core."""

import regex

from .timezones import timezone_info_list

_OFFSET_TEMPLATE = r"(.)%s$"
_NAME_TEMPLATE = r"(\W|\d|_)%s($|\W|(?=\d))"


def describe() -> tuple[
    list[tuple[list[str], str, int]],
    list[tuple[str, int]],
] | None:
    """Return ``(offsets, names)`` in the order used by ``_build_tz_regexes``."""
    offsets: list[tuple[list[str], str, int]] = []
    names: list[tuple[str, int]] = []
    for tz_info in timezone_info_list:
        replaces = tz_info.get("replace", [])
        for template in tz_info["regex_patterns"]:
            if template == _OFFSET_TEMPLATE:
                for name, offset in tz_info["timezones"]:
                    variants = _variants(name, replaces)
                    offsets.append((variants, name, offset))
            elif template == _NAME_TEMPLATE:
                for name, offset in tz_info["timezones"]:
                    for variant in _variants(name, replaces):
                        names.append((variant, offset))
            else:
                return None
    return offsets, names


def _variants(name: str, replaces: list[tuple[str, str]]) -> list[str]:
    return [name] + [
        regex.sub(replace, replacewith, name) for replace, replacewith in replaces
    ]
