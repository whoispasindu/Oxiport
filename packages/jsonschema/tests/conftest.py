"""Runs the unmodified upstream tests against the port, and gives the other tests the original library."""

from __future__ import annotations

import contextlib
import importlib
import importlib.util
import pkgutil
import sys
import warnings
from collections.abc import Generator, Iterator
from pathlib import Path
from types import ModuleType
from typing import Any

import pytest

import oxiport_jsonschema

UPSTREAM = Path(__file__).parent / "upstream"
TESTS = UPSTREAM / "jsonschema" / "tests"
PORT, ORIGINAL = "oxiport_jsonschema", "jsonschema"
COMMAND = "import runpy\n\nrunpy.run_module('oxiport_jsonschema', run_name='__main__')\n"
METADATA = "Metadata-Version: 2.4\nName: jsonschema\nVersion: 4.26.0\nLicense-Expression: MIT\n"

with warnings.catch_warnings():
    warnings.simplefilter("ignore", DeprecationWarning)
    for _found in pkgutil.iter_modules(oxiport_jsonschema.__path__, f"{PORT}."):
        if not _found.name.endswith("__main__"):
            importlib.import_module(_found.name)

_suite: dict[str, ModuleType] = {}


def _modules(package: str) -> dict[str, ModuleType]:
    return {name: module for name, module in sys.modules.items() if name.partition(".")[0] == package}


def _load_suite() -> None:
    spec = importlib.util.spec_from_file_location("jsonschema.tests._suite", TESTS / "_suite.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    _suite.update({"jsonschema.tests": ModuleType("jsonschema.tests"), "jsonschema.tests._suite": module})


@contextlib.contextmanager
def port_as_jsonschema(path: Path) -> Iterator[None]:
    """Make `import jsonschema` give the port in upstream tests."""
    if not path.is_relative_to(UPSTREAM):
        yield
        return
    original = _modules(ORIGINAL)
    for name in original:
        del sys.modules[name]
    sys.modules.update({name.removeprefix("oxiport_"): module for name, module in _modules(PORT).items()})
    try:
        with pytest.MonkeyPatch.context() as patch:
            patch.setenv("JSON_SCHEMA_TEST_SUITE", str(UPSTREAM / "json"))
            if not _suite:
                _load_suite()
            sys.modules.update(_suite)
            yield
    finally:
        for name in _modules(ORIGINAL):
            del sys.modules[name]
        sys.modules.update(original)


def pytest_collection_modifyitems(items: list[pytest.Item]) -> None:
    """Expect the failure of a test that joins a path of Windows and a URL in a way that fails since Python 3.14."""
    if sys.platform != "win32" or sys.version_info < (3, 14):
        return
    for item in items:
        if item.name == "test_it_retrieves_local_refs_via_urlopen":
            item.add_marker(pytest.mark.xfail(reason="fails with the original too", strict=True))


@pytest.hookimpl(wrapper=True)
def pytest_make_collect_report(collector: pytest.Collector) -> Generator[None, Any, Any]:
    with port_as_jsonschema(collector.path):
        return (yield)


@pytest.hookimpl(wrapper=True)
def pytest_runtest_protocol(item: pytest.Item) -> Generator[None, Any, Any]:
    if item.path.is_relative_to(UPSTREAM):
        _suite[f"jsonschema.tests.{item.path.stem}"] = item.module
    with port_as_jsonschema(item.path):
        return (yield)


@pytest.fixture(autouse=True)
def _names_of_the_port(request: pytest.FixtureRequest, tmp_path_factory: pytest.TempPathFactory) -> Iterator[None]:
    """Let `python -m jsonschema` and the metadata of the package be those of the port in upstream tests."""
    if request.path.name not in ("test_cli.py", "test_deprecations.py"):
        yield
        return
    folder = tmp_path_factory.mktemp("names")
    (folder / "command" / "jsonschema").mkdir(parents=True)
    (folder / "command" / "jsonschema" / "__init__.py").touch()
    (folder / "command" / "jsonschema" / "__main__.py").write_text(COMMAND, encoding="utf-8")
    (folder / "metadata" / "jsonschema-4.26.0.dist-info").mkdir(parents=True)
    (folder / "metadata" / "jsonschema-4.26.0.dist-info" / "METADATA").write_text(METADATA, encoding="utf-8")
    with pytest.MonkeyPatch.context() as patch:
        patch.setenv("PYTHONPATH", str(folder / "command"))
        patch.syspath_prepend(folder / "metadata")
        yield


@pytest.fixture(scope="session")
def _original_modules() -> dict[str, ModuleType]:
    pytest.importorskip(ORIGINAL)
    importlib.import_module("jsonschema.protocols")
    return _modules(ORIGINAL)


@pytest.fixture
def original(_original_modules: dict[str, ModuleType]) -> ModuleType:
    """The original library."""
    return _original_modules[ORIGINAL]
