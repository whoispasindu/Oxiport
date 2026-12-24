"""Runs the unmodified upstream tests against the port."""

from __future__ import annotations

import contextlib
import importlib
import importlib.util
import pkgutil
import sys
from collections.abc import Generator, Iterator
from pathlib import Path
from types import ModuleType
from typing import Any

import pytest

import oxiport_qrcode

UPSTREAM = Path(__file__).parent / "upstream"
TESTS = UPSTREAM / "qrcode" / "tests"
COMMAND = "from oxiport_qrcode.console_scripts import main\n\nmain()\n"

for found in pkgutil.walk_packages(oxiport_qrcode.__path__, "oxiport_qrcode."):
    if not found.name.endswith(("__main__", "_core")):
        importlib.import_module(found.name)


def _load_tests(name: str, file: str) -> ModuleType:
    spec = importlib.util.spec_from_file_location(name, TESTS / file)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


CONSTANTS = _load_tests("qrcode.tests.consts", "consts.py")


def _modules(package: str) -> dict[str, ModuleType]:
    return {name: module for name, module in sys.modules.items() if name.split(".")[0] == package}


@contextlib.contextmanager
def port_as_qrcode(path: Path) -> Iterator[None]:
    """Make `import qrcode` give the port in upstream tests."""
    if not path.is_relative_to(UPSTREAM):
        yield
        return
    original = _modules("qrcode")
    for name in original:
        del sys.modules[name]
    renamed = {name.removeprefix("oxiport_"): module for name, module in _modules("oxiport_qrcode").items()}
    sys.modules.update(renamed)
    sys.modules["qrcode.tests"] = ModuleType("qrcode.tests")
    sys.modules["qrcode.tests.consts"] = CONSTANTS
    try:
        yield
    finally:
        for name in _modules("qrcode"):
            del sys.modules[name]
        sys.modules.update(original)


def pytest_collection_modifyitems(items: list[pytest.Item]) -> None:
    for item in items:
        if not item.path.is_relative_to(UPSTREAM):
            continue
        module = getattr(item.module, "qrcode", oxiport_qrcode)
        assert module is oxiport_qrcode
        if sys.platform == "win32" and item.name == "test_change":
            item.add_marker(pytest.mark.skip(reason="uses a date format that Windows does not have"))
        if sys.platform == "win32" and "dummy_image" in item.fixturenames:
            item.add_marker(pytest.mark.skip(reason="opens a file twice, which Windows does not allow"))


@pytest.hookimpl(wrapper=True)
def pytest_make_collect_report(collector: pytest.Collector) -> Generator[None, Any, Any]:
    with port_as_qrcode(collector.path):
        return (yield)


@pytest.hookimpl(wrapper=True)
def pytest_runtest_protocol(item: pytest.Item) -> Generator[None, Any, Any]:
    with port_as_qrcode(item.path):
        return (yield)


@pytest.fixture(autouse=True)
def names_of_the_port(request: pytest.FixtureRequest, tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    """Make upstream tests that start `python -m qrcode` or remove `qrcode.image.pil` do that with the port."""
    if not request.path.is_relative_to(UPSTREAM):
        return
    if "missing" in request.node.name:
        monkeypatch.delitem(sys.modules, "oxiport_qrcode.image.pil", raising=False)
    package = tmp_path / "path" / "qrcode"
    package.mkdir(parents=True)
    (package / "__init__.py").touch()
    (package / "__main__.py").write_text(COMMAND, encoding="utf-8")
    monkeypatch.setenv("PYTHONPATH", str(package.parent))
