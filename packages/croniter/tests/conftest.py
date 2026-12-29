"""Run the upstream tests with the port and expose the installed original."""

import importlib.util
import os
import subprocess
import sys
from pathlib import Path

import pytest

import oxiport_croniter as port

_UPSTREAM = Path(__file__).parent / "upstream"
_NOT_ON_WINDOWS = (
    "test_date_arithmetic_past_calendar_bounds_raises_croniter_error",
    "test_year_wrap_past_calendar_bounds_raises_croniter_error",
    "test_issue_138_dt_to_ts",
)


def _load_module(name, path, search_paths=None):
    spec = importlib.util.spec_from_file_location(name, path, submodule_search_locations=search_paths)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


_TESTS_PKG = _load_module("croniter.tests", _UPSTREAM / "__init__.py", [str(_UPSTREAM)])
_BASE_MOD = _load_module("croniter.tests.base", _UPSTREAM / "base.py")
_TESTS_PKG.base = _BASE_MOD

_MODULES = {
    "croniter": port,
    "croniter.croniter": port.cron_m,
    "croniter.tests": _TESTS_PKG,
    "croniter.tests.base": _BASE_MOD,
}


@pytest.hookimpl(hookwrapper=True)
def pytest_make_collect_report(collector):
    if _UPSTREAM in getattr(collector, "path", _UPSTREAM).parents:
        with pytest.MonkeyPatch.context() as monkeypatch:
            for name, module in _MODULES.items():
                monkeypatch.setitem(sys.modules, name, module)
            yield
    else:
        yield


@pytest.fixture(autouse=True)
def _upstream_modules(request, monkeypatch, tmp_path):
    if _UPSTREAM not in request.node.path.parents:
        return
    for name, module in _MODULES.items():
        monkeypatch.setitem(sys.modules, name, module)
    if request.node.name == "test_nth_out_of_range_without_asserts":
        shim = tmp_path / "shim"
        shim.mkdir()
        (shim / "croniter.py").write_text("from oxiport_croniter import *\n", encoding="utf-8")
        real_run = subprocess.run

        def run_with_port(*args, **kwargs):
            env = dict(kwargs.get("env") or os.environ)
            existing = env.get("PYTHONPATH", "")
            env["PYTHONPATH"] = os.pathsep.join(p for p in (str(shim), existing) if p)
            kwargs["env"] = env
            return real_run(*args, **kwargs)

        monkeypatch.setattr(subprocess, "run", run_with_port)


def pytest_collection_modifyitems(items):
    if sys.platform != "win32":
        return
    skip = pytest.mark.skip(reason="fails on Windows with the original too")
    for item in items:
        if _UPSTREAM in item.path.parents and item.name.startswith(_NOT_ON_WINDOWS):
            item.add_marker(skip)


@pytest.fixture(scope="session")
def original():
    """The reference library, when installed."""
    return pytest.importorskip("croniter")
