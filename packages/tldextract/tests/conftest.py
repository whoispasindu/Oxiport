"""Runs the unmodified upstream tests against the port."""

from __future__ import annotations

import contextlib
import os
import sys
import tempfile
from collections.abc import Generator, Iterator
from pathlib import Path
from typing import Any

import pytest

import oxiport_tldextract

UPSTREAM = Path(__file__).parent / "upstream"
REPOSITORY = Path(__file__).parents[3]
PORT = Path(oxiport_tldextract.__file__).parent
STAND_IN = f"""
__path__ = [{str(PORT)!r}]
__file__ = {str(PORT / "__init__.py")!r}
exec(compile(open(__file__, encoding="utf-8").read(), __file__, "exec"))
"""

_folder = tempfile.TemporaryDirectory()
_modules: dict[str, Any] = {}


def _take_modules() -> dict[str, Any]:
    names = [name for name in sys.modules if name.split(".")[0] == "tldextract"]
    return {name: sys.modules.pop(name) for name in names}


@contextlib.contextmanager
def port_as_tldextract(path: Path) -> Iterator[None]:
    """Make `import tldextract` load the port in upstream tests, also in the programs that they start."""
    if not path.is_relative_to(UPSTREAM):
        yield
        return
    original, python_path = _take_modules(), os.environ.get("PYTHONPATH")
    sys.modules.update(_modules)
    paths = [_folder.name, str(UPSTREAM.parent)]
    sys.path[:0] = paths
    os.environ["PYTHONPATH"] = os.pathsep.join(filter(None, [_folder.name, python_path]))
    try:
        yield
        assert Path(sys.modules["tldextract"].__file__).parent == PORT
    finally:
        for entry in paths:
            sys.path.remove(entry)
        if python_path is None:
            del os.environ["PYTHONPATH"]
        else:
            os.environ["PYTHONPATH"] = python_path
        _modules.update(_take_modules())
        sys.modules.update(original)


def pytest_plugin_registered(plugin: Any, manager: pytest.PytestPluginManager) -> None:
    """Load the upstream conftest here, because pytest would load it before the hooks below are active."""
    if getattr(plugin, "__file__", None) != __file__:
        return
    package = Path(_folder.name) / "tldextract"
    package.mkdir()
    (package / "__init__.py").write_text(STAND_IN, encoding="utf-8")
    with port_as_tldextract(UPSTREAM):
        manager._importconftest(
            UPSTREAM / "conftest.py", "importlib", rootpath=REPOSITORY, consider_namespace_packages=False
        )


@pytest.hookimpl(wrapper=True)
def pytest_make_collect_report(collector: pytest.Collector) -> Generator[None, Any, Any]:
    with port_as_tldextract(collector.path):
        return (yield)


@pytest.hookimpl(wrapper=True)
def pytest_runtest_protocol(item: pytest.Item) -> Generator[None, Any, Any]:
    with port_as_tldextract(item.path):
        return (yield)
