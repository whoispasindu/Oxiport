"""Run the upstream tests with the port and expose the installed original."""

import contextlib
import importlib
import sys
from pathlib import Path

import pytest

import oxiport_html5lib as port

collect_ignore_glob = ["upstream/html5lib_port/tests/testdata/*"]

_HERE = Path(__file__).parent
_UPSTREAM = _HERE / "upstream"
_TESTDATA_PY = _HERE / "test_testdata.py"

_SUBMODULES = (
    "_ihatexml",
    "_inputstream",
    "_tokenizer",
    "_trie",
    "_trie._base",
    "_trie.py",
    "_utils",
    "constants",
    "filters",
    "filters.alphabeticalattributes",
    "filters.base",
    "filters.inject_meta_charset",
    "filters.lint",
    "filters.optionaltags",
    "filters.sanitizer",
    "filters.whitespace",
    "html5parser",
    "serializer",
    "treeadapters",
    "treeadapters.sax",
    "treebuilders",
    "treebuilders.base",
    "treebuilders.dom",
    "treebuilders.etree",
    "treewalkers",
    "treewalkers.base",
    "treewalkers.dom",
    "treewalkers.etree",
)

_OPTIONAL_SUBMODULES = (
    "treeadapters.genshi",
    "treebuilders.etree_lxml",
    "treewalkers.etree_lxml",
    "treewalkers.genshi",
)


def _load_modules():
    modules = {"html5lib": port}
    for name in _SUBMODULES:
        modules[f"html5lib.{name}"] = importlib.import_module(f"oxiport_html5lib.{name}")
    for name in _OPTIONAL_SUBMODULES:
        with contextlib.suppress(ImportError):
            modules[f"html5lib.{name}"] = importlib.import_module(f"oxiport_html5lib.{name}")
    return modules


_MODULES = _load_modules()


def _uses_port_alias(path):
    return path == _TESTDATA_PY or _UPSTREAM in path.parents


@pytest.hookimpl(hookwrapper=True)
def pytest_make_collect_report(collector):
    path = getattr(collector, "path", None)
    if path is not None and _uses_port_alias(path):
        with pytest.MonkeyPatch.context() as monkeypatch:
            for name, module in _MODULES.items():
                monkeypatch.setitem(sys.modules, name, module)
            yield
    else:
        yield


def pytest_collection_modifyitems(items):
    for item in items:
        if item.path.name == "test_encoding.py" and "' + '2\">')" in item.name:
            item.add_marker(pytest.mark.xfail(reason="html5lib 1.1 fails too", strict=True))


@pytest.fixture(autouse=True)
def _upstream_modules(request, monkeypatch):
    if _uses_port_alias(request.node.path):
        for name, module in _MODULES.items():
            monkeypatch.setitem(sys.modules, name, module)


@pytest.fixture(scope="session")
def original():
    """The reference library, when installed."""
    return pytest.importorskip("html5lib")
