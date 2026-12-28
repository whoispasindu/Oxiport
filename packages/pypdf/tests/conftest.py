"""Runs the unmodified upstream tests against the port, and gives our tests the original library."""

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

import oxiport_pypdf

HERE = Path(__file__).parent
UPSTREAM = HERE / "upstream"
RESOURCES = HERE / "resources"
SAMPLES = HERE / "sample-files"
MARKERS = (
    "slow: takes more than a second",
    "samples: reads files from https://github.com/py-pdf/sample-files",
    "enable_socket: downloads files",
)
TIME_FACTOR = 6 if sys.platform == "darwin" else 1
SUBPROCESS = '''"""Gives the port to programs that the upstream tests start."""

import importlib
import pkgutil
import sys

import oxiport_pypdf

for found in pkgutil.walk_packages(oxiport_pypdf.__path__, "oxiport_pypdf."):
    try:
        sys.modules[found.name.removeprefix("oxiport_")] = importlib.import_module(found.name)
    except ImportError:
        pass
sys.modules["pypdf"] = oxiport_pypdf
'''


def _modules(library: ModuleType) -> dict[str, ModuleType]:
    modules = {library.__name__: library}
    for found in pkgutil.walk_packages(library.__path__, library.__name__ + "."):
        with contextlib.suppress(ImportError):
            modules[found.name] = importlib.import_module(found.name)
    return modules


PORT = {name.removeprefix("oxiport_"): module for name, module in _modules(oxiport_pypdf).items()}


def _names() -> list[str]:
    return [name for name in sys.modules if name.partition(".")[0] == "pypdf"]


def _upstream_package() -> ModuleType:
    spec = importlib.util.spec_from_file_location("tests", UPSTREAM / "__init__.py")
    package = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(package)
    return package


@pytest.fixture(scope="session")
def _program_path(tmp_path_factory: pytest.TempPathFactory) -> str:
    folder = tmp_path_factory.mktemp("port")
    (folder / "pypdf.py").write_text(SUBPROCESS, encoding="utf-8")
    return str(folder)


@contextlib.contextmanager
def port_as_pypdf(path: Path) -> Iterator[None]:
    """Make `import pypdf` give the port in upstream tests, and `import tests` their own folder."""
    if not path.is_relative_to(UPSTREAM):
        yield
        return
    with pytest.MonkeyPatch.context() as patch:
        for name in _names():
            patch.delitem(sys.modules, name)
        for name, module in PORT.items():
            patch.setitem(sys.modules, name, module)
        if "tests" not in sys.modules:
            sys.modules["tests"] = _upstream_package()
        yield


class UseThePort:
    """Switches to the port while pytest collects or runs upstream tests."""

    @pytest.hookimpl(wrapper=True, tryfirst=True)
    def pytest_make_collect_report(self, collector: pytest.Collector) -> Generator[None, Any, Any]:
        with port_as_pypdf(collector.path):
            return (yield)

    @pytest.hookimpl(wrapper=True, tryfirst=True)
    def pytest_runtest_protocol(self, item: pytest.Item) -> Generator[None, Any, Any]:
        with port_as_pypdf(item.path):
            return (yield)


def _give_more_time(item: pytest.Item) -> None:
    marker = item.get_closest_marker("timeout")
    if marker is None or TIME_FACTOR == 1:
        return
    options = dict(marker.kwargs)
    limit = marker.args[0] if marker.args else options.pop("timeout")
    item.add_marker(pytest.mark.timeout(limit * TIME_FACTOR, **options), append=False)


def pytest_configure(config: pytest.Config) -> None:
    config.pluginmanager.register(UseThePort())
    for line in MARKERS:
        config.addinivalue_line("markers", line)


def pytest_collection_modifyitems(config: pytest.Config, items: list[pytest.Item]) -> None:
    """Leave out what needs the network or files that are not there."""
    downloads = [item for item in items if item.get_closest_marker("enable_socket")]
    config.hook.pytest_deselected(items=downloads)
    left_out = set(downloads)
    items[:] = [item for item in items if item not in left_out]
    for item in items:
        if not item.path.is_relative_to(UPSTREAM):
            continue
        _give_more_time(item)
        if not RESOURCES.is_dir():
            item.add_marker(pytest.mark.skip(reason="python scripts/samples.py pypdf downloads the sample files"))
        elif item.get_closest_marker("samples") and not SAMPLES.is_dir():
            item.add_marker(pytest.mark.skip(reason="needs the repository py-pdf/sample-files"))


@pytest.fixture(autouse=True)
def _programs_use_the_port(request: pytest.FixtureRequest, _program_path: str, monkeypatch: pytest.MonkeyPatch) -> None:
    if request.node.path.is_relative_to(UPSTREAM):
        monkeypatch.setenv("PYTHONPATH", _program_path)


@pytest.fixture(scope="session")
def _original_modules() -> dict[str, ModuleType]:
    others = {name: sys.modules.pop(name) for name in _names()}
    try:
        return _modules(pytest.importorskip("pypdf"))
    finally:
        for name in _names():
            del sys.modules[name]
        sys.modules.update(others)


@pytest.fixture
def original(_original_modules: dict[str, ModuleType], monkeypatch: pytest.MonkeyPatch) -> ModuleType:
    """The original library, which finds its own modules as long as the test runs."""
    for name, module in _original_modules.items():
        monkeypatch.setitem(sys.modules, name, module)
    return _original_modules["pypdf"]
