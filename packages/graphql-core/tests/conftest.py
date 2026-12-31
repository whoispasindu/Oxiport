"""Redirect upstream imports during collection and execution."""

import sys
from contextlib import contextmanager
from importlib import import_module
from pathlib import Path
from pkgutil import walk_packages

import pytest

import oxiport_graphql as port

_UPSTREAM = Path(__file__).parent / "upstream"
_MODULES = {"graphql": port}
for info in walk_packages(port.__path__, port.__name__ + "."):
    _MODULES["graphql" + info.name[len(port.__name__) :]] = import_module(info.name)


@contextmanager
def _redirected():
    """Let `graphql` and `tests` mean the port and the upstream tests."""
    modules = {
        **_MODULES,
        "tests": import_module("upstream"),
        "tests.star_wars_data": import_module("upstream.star_wars_data"),
    }
    before = {name: sys.modules.get(name) for name in modules}
    sys.modules.update(modules)
    try:
        yield
    finally:
        for name, module in before.items():
            if module is None:
                sys.modules.pop(name, None)
            else:
                sys.modules[name] = module


def pytest_configure(config):
    """Run the upstream benchmarks once each, as the original's own settings do."""
    config.option.benchmark_disable = True


@pytest.hookimpl(hookwrapper=True)
def pytest_make_collect_report(collector):
    path = getattr(collector, "path", None)
    if path and (path == _UPSTREAM or _UPSTREAM in path.parents):
        with _redirected():
            yield
    else:
        yield


@pytest.hookimpl(hookwrapper=True)
def pytest_runtest_protocol(item):
    if _UPSTREAM in item.path.parents:
        with _redirected():
            yield
    else:
        yield


@pytest.fixture(scope="session")
def original():
    """Load the reference package only for tests which need it."""
    return pytest.importorskip("graphql")
