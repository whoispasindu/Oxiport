"""Hands work to the Rust code, unless the program changed the library: then the original Python code runs."""

from __future__ import annotations

import sys

from oxiport_qrcode._guard import PACKAGE, is_plain, is_unchanged

TYPE_CHECKING = False
if TYPE_CHECKING:
    from typing import Any

    from oxiport_qrcode.main import QRCode

try:
    from oxiport_qrcode import _core
except ImportError as error:
    if "subinterpreter" not in str(error):
        raise
    _core = None

IS_HOME = _core is not None and _core.is_home()
"""Whether the Rust code can run in this interpreter."""

HOOKS = frozenset(("__getattribute__", "__getattr__", "__setattr__", "__delattr__"))
"""Methods with which a class can change what its attributes do."""

_STATE = frozenset(("modules", "modules_count", "data_cache", "data_list", "error_correction"))
_FIT = HOOKS | {"version", "best_fit", "_set_version"}
_MAKE = _FIT | {
    "mask_pattern",
    "best_mask_pattern",
    "makeImpl",
    "map_data",
    "setup_position_adjust_pattern",
    "setup_position_probe_pattern",
    "setup_timing_pattern",
    "setup_type_info",
    "setup_type_number",
}
_REFUSED = (KeyError, TypeError, ValueError, OverflowError)


def version() -> str:
    """The version of the port."""
    if _core is not None:
        return _core.__version__
    from importlib import metadata

    return metadata.version("oxiport-qrcode")


def _is_ready(qr: QRCode, methods: frozenset[str]) -> bool:
    return IS_HOME and is_unchanged("main", "util", "base", "LUT") and is_plain(qr, methods, _STATE)


def _library(name: str) -> dict[str, Any]:
    return vars(sys.modules[f"{PACKAGE}.{name}"])


def make(qr: QRCode, fit: Any) -> bool:
    """Do what `QRCode.make` does, or nothing if the original has to do it."""
    if not _is_ready(qr, _MAKE):
        return False
    state, blanks = vars(qr), _library("main")["precomputed_qr_blanks"]
    if type(blanks) is not dict:
        return False
    try:
        version, cache = state["_version"], state["data_cache"]
        if cache is not None and type(cache) is not list:
            return False
        made = _core.make(
            state["data_list"],
            _library("util")["QRData"],
            state["error_correction"],
            version,
            state["_mask_pattern"],
            cache,
            blanks,
            bool(fit),
        )
    except _REFUSED:
        return False
    if made is None:
        return False
    versions, new_cache, modules = made
    state["_version"] = versions[-1]
    state["data_cache"] = cache if new_cache is None else new_cache
    state["modules_count"] = len(modules)
    state["modules"] = modules
    return True


def best_fit(qr: QRCode, start: Any) -> bool:
    """Do what `QRCode.best_fit` does, or nothing if the original has to do it."""
    if not _is_ready(qr, _FIT):
        return False
    state = vars(qr)
    try:
        data, level = state["data_list"], state["error_correction"]
        versions = _core.fit(data, _library("util")["QRData"], level, 1 if start is None else start)
    except _REFUSED:
        return False
    if versions is None:
        return False
    for version in versions:
        qr._set_version(version)
    return True


def get_ascii(qr: QRCode, tty: Any, invert: Any) -> str | None:
    """The text that `QRCode.get_ascii` returns, or `None` if the original has to make it."""
    if not IS_HOME or type(tty) is not bool or type(invert) is not bool:
        return None
    try:
        return _core.draw_text(qr.modules, qr.modules_count, qr.border, tty, invert)
    except _REFUSED:
        return None
