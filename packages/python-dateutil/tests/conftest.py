"""Run the upstream tests with the port and expose the installed original."""

import importlib
import importlib.machinery
import importlib.util
import sys
import time
from pathlib import Path
from types import ModuleType

import pytest

import oxiport_dateutil
import oxiport_dateutil.easter
import oxiport_dateutil.parser
import oxiport_dateutil.relativedelta
import oxiport_dateutil.rrule
import oxiport_dateutil.tz
import oxiport_dateutil.utils

_UPSTREAM = Path(__file__).parent / "upstream"
_MARKERS = (
    "gettz",
    "import_star",
    "isoparser",
    "no_cover",
    "parserinfo",
    "rrule",
    "rruleset",
    "rrulestr",
    "smoke",
    "tz_resolve_imaginary",
    "tzdata_properties",
    "tzfile",
    "tzlocal",
    "tzoffset",
    "tzstr",
)
_DESELECTED_IMPORT_TESTS = frozenset(
    (
        "test_version_matches_distribution_metadata",
        "test_import_without_six",
        "test_lazy_import_zoneinfo",
        "test_import_zone_info_direct",
        "test_import_zone_info_from",
        "test_import_zone_info_star",
    )
)

_SYSTEM_DATA = "some systems, such as Ubuntu, store old links as zones of their own"
_SYSTEM_FAILURES = {
    "test_gettz_link[tzpath-Europe/Monaco-Europe/Paris]": _SYSTEM_DATA,
    "test_dst_matches_tzdata_zi[tzpath]": _SYSTEM_DATA,
}
if {"UTC", "GMT"} & set(time.tzname):
    _SYSTEM_FAILURES["test_gettz_local_abbreviation_without_time_zone_data"] = "the local time zone is UTC or GMT"
if not Path("/etc/localtime").exists():
    _SYSTEM_FAILURES["test_tzlocal_local_time_trim_colon"] = "this system has no /etc/localtime"


class _PortAliasLoader:
    """Loads an `oxiport_dateutil` module under its `dateutil` alias without mutating `__spec__`."""

    def __init__(self, target):
        self._target = target
        self._saved_spec = None

    def create_module(self, spec):
        module = importlib.import_module(self._target)
        self._saved_spec = getattr(module, "__spec__", None)
        return module

    def exec_module(self, module):
        if self._saved_spec is not None:
            module.__spec__ = self._saved_spec


class _PortFinder:
    """Redirects `dateutil` imports to `oxiport_dateutil` during upstream tests."""

    def find_spec(self, fullname, path=None, target=None):
        if fullname == "dateutil":
            real = "oxiport_dateutil"
        elif fullname.startswith("dateutil."):
            real = "oxiport_" + fullname
        else:
            return None
        real_spec = importlib.util.find_spec(real)
        if real_spec is None:
            return None
        is_pkg = real_spec.submodule_search_locations is not None
        spec = importlib.machinery.ModuleSpec(fullname, _PortAliasLoader(real), is_package=is_pkg)
        if is_pkg:
            spec.submodule_search_locations = list(real_spec.submodule_search_locations)
        return spec


_FINDER = _PortFinder()


def _install_finder():
    if _FINDER not in sys.meta_path:
        sys.meta_path.insert(0, _FINDER)
    sys.modules["dateutil"] = oxiport_dateutil


def _install_tests_package():
    """Give the upstream tests the package name `tests`, which they use to import their helpers."""
    package = ModuleType("tests")
    package.__path__ = [str(_UPSTREAM)]
    sys.modules.setdefault("tests", package)


_install_finder()
_install_tests_package()


def pytest_configure(config):
    for name in _MARKERS:
        config.addinivalue_line("markers", f"{name}: used by the upstream tests")


def pytest_collection_modifyitems(config, items):
    kept = []
    deselected = []
    for item in items:
        if (
            _UPSTREAM in item.path.parents
            and item.path.name == "test_imports.py"
            and item.name in _DESELECTED_IMPORT_TESTS
        ):
            deselected.append(item)
        else:
            kept.append(item)
        if _UPSTREAM in item.path.parents and item.name in _SYSTEM_FAILURES:
            item.add_marker(pytest.mark.xfail(reason=_SYSTEM_FAILURES[item.name], strict=False))
    if deselected:
        config.hook.pytest_deselected(items=deselected)
        items[:] = kept


def _dateutil_module_names():
    return [name for name in sys.modules if name == "dateutil" or name.startswith("dateutil.")]


@pytest.fixture(scope="session")
def _original_modules():
    saved = {name: sys.modules.pop(name) for name in _dateutil_module_names()}
    had_finder = _FINDER in sys.meta_path
    if had_finder:
        sys.meta_path.remove(_FINDER)
    try:
        pytest.importorskip("dateutil")
        for sub in ("easter", "parser", "parser.isoparser", "relativedelta", "rrule", "tz", "utils"):
            importlib.import_module(f"dateutil.{sub}")
        return {name: sys.modules[name] for name in _dateutil_module_names()}
    finally:
        for name in _dateutil_module_names():
            del sys.modules[name]
        if had_finder:
            sys.meta_path.insert(0, _FINDER)
        sys.modules.update(saved)


@pytest.fixture
def original(_original_modules, monkeypatch):
    """The installed `python-dateutil` library, when available."""
    monkeypatch.setattr(sys, "meta_path", [f for f in sys.meta_path if f is not _FINDER])
    for name in _dateutil_module_names():
        monkeypatch.delitem(sys.modules, name, raising=False)
    for name, module in _original_modules.items():
        monkeypatch.setitem(sys.modules, name, module)
    return _original_modules["dateutil"]
