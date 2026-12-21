"""Make `import icalendar` mean oxiport_icalendar in these tests, and give access to the original."""

from __future__ import annotations

import contextlib
import importlib
import importlib.util
import pkgutil
import sys
from collections.abc import Callable, Iterator
from contextlib import AbstractContextManager
from importlib.machinery import ModuleSpec
from pathlib import Path
from types import ModuleType
from typing import Any

import pytest

import oxiport_icalendar

UPSTREAM = Path(__file__).parent / "upstream"
ORIGINAL: dict[str, ModuleType] = {}

collect_ignore = [
    "upstream/test_funding_json.py",
    "upstream/test_generate_windows_to_olson_mapping.py",
    "upstream/test_with_doctest.py",
]


class TestsFinder:
    """Import `icalendar.tests` from the upstream folder."""

    @staticmethod
    def find_spec(name: str, path: Any = None, target: Any = None) -> ModuleSpec | None:
        if name != "icalendar.tests":
            return None
        return importlib.util.spec_from_file_location(
            name, UPSTREAM / "__init__.py", submodule_search_locations=[str(UPSTREAM)]
        )


def port_modules() -> dict[str, ModuleType]:
    """Return the port's modules under the original's names."""
    names = [module.name for module in pkgutil.walk_packages(oxiport_icalendar.__path__, "oxiport_icalendar.")]
    return {name.removeprefix("oxiport_"): importlib.import_module(name) for name in ["oxiport_icalendar", *names]}


def take_modules() -> dict[str, ModuleType]:
    names = [name for name in sys.modules if name.partition(".")[0] == "icalendar"]
    return {name: sys.modules.pop(name) for name in names}


@contextlib.contextmanager
def use_original() -> Iterator[ModuleType]:
    port = take_modules()
    sys.modules.update(ORIGINAL)
    sys.meta_path.remove(TestsFinder)
    try:
        yield importlib.import_module("icalendar")
    finally:
        ORIGINAL.update(take_modules())
        sys.meta_path.insert(0, TestsFinder)
        sys.modules.update(port)


sys.meta_path.insert(0, TestsFinder)
sys.modules.update(port_modules())


@pytest.fixture(scope="session")
def original() -> Callable[[], AbstractContextManager[ModuleType]]:
    """Return a context manager in which `icalendar` is the original library."""
    return use_original


@pytest.fixture(autouse=True)
def fresh_time_zones(request: pytest.FixtureRequest) -> Iterator[None]:
    """Clear the shared time zone cache where a test would otherwise depend on the test order."""
    if request.node.name.startswith("test_timezone_id_resolves"):
        tzp = request.getfixturevalue("tzp")
        tzp.use(tzp.name)
    yield
    if UPSTREAM not in request.path.parents:
        oxiport_icalendar.use_zoneinfo()


def pytest_collection_modifyitems(items: list[pytest.Item]) -> None:
    if sys.platform != "win32":
        return
    reason = "upstream decodes ^n as os.linesep, so this fails on Windows with icalendar too"
    for item in items:
        name = item.name.partition("[")[0]
        newline = name == "test_all_parameters" and "<lambda>" in item.name
        if newline or name == "test_unrecognized_parameter_is_decoded_not_verbatim":
            item.add_marker(pytest.mark.xfail(reason=reason, strict=False))
