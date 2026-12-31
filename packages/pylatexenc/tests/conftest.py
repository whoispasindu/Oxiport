"""Run upstream tests with the port and keep the reference import available."""

import logging
import sys
from importlib import import_module
from pathlib import Path

import pytest

import oxiport_pylatexenc as port

_UPSTREAM = Path(__file__).parent / "upstream"
_MODULES = {"pylatexenc": port}
for _name in (
    "_util",
    "version",
    "latexwalker",
    "latexwalker._defaultspecs",
    "latexwalker.__main__",
    "macrospec",
    "macrospec._argparsers",
    "latex2text",
    "latex2text._defaultspecs",
    "latex2text.__main__",
    "latexencode",
    "latexencode._partial_latex_encoder",
    "latexencode._unicode_to_latex_encoder",
    "latexencode._uni2latexmap",
    "latexencode._uni2latexmap_xml",
    "latexencode.__main__",
):
    _MODULES[f"pylatexenc.{_name}"] = import_module(f"oxiport_pylatexenc.{_name}")


def _alias(monkeypatch):
    for name, module in _MODULES.items():
        monkeypatch.setitem(sys.modules, name, module)
    loggers = logging.Logger.manager.loggerDict
    for name in ("latexencode", "latexwalker", "latex2text"):
        monkeypatch.setitem(loggers, f"pylatexenc.{name}", logging.getLogger(f"oxiport_pylatexenc.{name}"))


@pytest.hookimpl(hookwrapper=True)
def pytest_make_collect_report(collector):
    if _UPSTREAM in getattr(collector, "path", _UPSTREAM).parents:
        with pytest.MonkeyPatch.context() as monkeypatch:
            _alias(monkeypatch)
            yield
    else:
        yield


def pytest_collection_modifyitems(items):
    """Mark the upstream test that puts a Windows path into LaTeX, where the backslashes are macros."""
    if sys.platform != "win32":
        return
    for item in items:
        if item.name == "test_input_strict_sibling_directory" and _UPSTREAM in item.path.parents:
            item.add_marker(pytest.mark.xfail(reason="Windows path in LaTeX; the original fails too", strict=True))


@pytest.fixture(autouse=True)
def _upstream_modules(request, monkeypatch):
    if _UPSTREAM in request.node.path.parents:
        _alias(monkeypatch)


@pytest.fixture(scope="session")
def original():
    """The reference library, when installed."""
    library = pytest.importorskip("pylatexenc")
    for name in ("latexwalker", "latex2text", "latexencode", "macrospec"):
        import_module(f"pylatexenc.{name}")
    return library
