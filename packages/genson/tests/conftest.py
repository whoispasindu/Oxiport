"""Run the upstream suite against the port, including CLI subprocesses."""

import os
import sys
from importlib import import_module
from pathlib import Path

import pytest

import oxiport_genson as port

_UPSTREAM = Path(__file__).parent / "upstream"
_MODULES = {"genson": port}
for suffix in (
    "schema",
    "schema.builder",
    "schema.node",
    "schema.strategies",
    "schema.strategies.array",
    "schema.strategies.base",
    "schema.strategies.enum",
    "schema.strategies.object",
    "schema.strategies.scalar",
):
    _MODULES[f"genson.{suffix}"] = import_module(f"oxiport_genson.{suffix}")


@pytest.hookimpl(hookwrapper=True)
def pytest_make_collect_report(collector):
    if _UPSTREAM in getattr(collector, "path", _UPSTREAM).parents:
        with pytest.MonkeyPatch.context() as monkeypatch:
            for name, module in _MODULES.items():
                monkeypatch.setitem(sys.modules, name, module)
            yield
    else:
        yield


@pytest.fixture(scope="session")
def _cli_shim(tmp_path_factory):
    root = tmp_path_factory.mktemp("genson-cli")
    package = root / "genson"
    package.mkdir()
    (package / "__init__.py").write_text("", encoding="utf-8")
    (package / "__main__.py").write_text(
        'import runpy\nrunpy.run_module("oxiport_genson.__main__", run_name="__main__", alter_sys=True)\n',
        encoding="utf-8",
    )
    yield root
    (package / "__main__.py").unlink()
    (package / "__init__.py").unlink()
    package.rmdir()
    root.rmdir()


@pytest.fixture(autouse=True)
def _upstream_modules(request, monkeypatch):
    if _UPSTREAM in request.node.path.parents:
        for name, module in _MODULES.items():
            monkeypatch.setitem(sys.modules, name, module)
        shim = request.getfixturevalue("_cli_shim")
        paths = [str(shim), str(Path(port.__file__).parents[1])]
        if old := os.environ.get("PYTHONPATH"):
            paths.append(old)
        monkeypatch.setenv("PYTHONPATH", os.pathsep.join(paths))
        monkeypatch.setenv("PYTHONDONTWRITEBYTECODE", "1")


@pytest.fixture(scope="session")
def original():
    """The installed reference, when available."""
    return pytest.importorskip("genson")
