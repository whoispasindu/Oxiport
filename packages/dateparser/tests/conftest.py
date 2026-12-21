"""Make `import dateparser` mean oxiport_dateparser in these tests, and give access to the original."""

from __future__ import annotations

import contextlib
import importlib
import importlib.util
import os
import sys
from collections.abc import Callable, Iterator
from contextlib import AbstractContextManager
from pathlib import Path
from types import ModuleType

import pytest

HERE = Path(__file__).parent
sys.path[:0] = [str(HERE / "support"), str(HERE / "upstream_scripts")]

import names  # noqa: E402

UPSTREAM = HERE / "upstream"
ORIGINAL: dict[str, ModuleType] = {}

collect_ignore = ["upstream_scripts", "upstream/benchmarks"]
if sys.platform == "win32":
    collect_ignore.append("upstream/test_date.py")


@contextlib.contextmanager
def use_original() -> Iterator[ModuleType]:
    port = names.remove()
    sys.modules.update(ORIGINAL)
    try:
        yield importlib.import_module("dateparser")
    finally:
        ORIGINAL.update(names.take_modules())
        names.install()
        sys.modules.update(port)


def load_upstream_package() -> None:
    """Import upstream's `tests` package, which its test modules take helpers from."""
    spec = importlib.util.spec_from_file_location(
        "tests", UPSTREAM / "__init__.py", submodule_search_locations=[str(UPSTREAM)]
    )
    module = importlib.util.module_from_spec(spec)
    sys.modules["tests"] = module
    spec.loader.exec_module(module)


names.install()
load_upstream_package()
os.environ["PYTHONPATH"] = os.pathsep.join(
    filter(None, [str(HERE / "support" / "child"), os.environ.get("PYTHONPATH")])
)


@pytest.fixture(scope="session")
def original() -> Callable[[], AbstractContextManager[ModuleType]]:
    """Return a context manager in which `dateparser` is the original library."""
    return use_original


def pytest_collection_modifyitems(items: list[pytest.Item]) -> None:
    if sys.platform != "win32":
        return
    reason = "Windows has no local time for negative timestamps, so this fails with dateparser too"
    for item in items:
        if item.name.startswith("test_parse_negative_timestamp"):
            item.add_marker(pytest.mark.xfail(reason=reason, strict=False))
