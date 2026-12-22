"""Make `import dateparser` mean oxiport_dateparser in these tests, and give access to the original."""

from __future__ import annotations

import contextlib
import importlib
import importlib.util
import os
import platform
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
IS_MUSL = sys.platform == "linux" and platform.libc_ver()[0] != "glibc"
IS_INTEL_MAC = sys.platform == "darwin" and platform.machine() == "x86_64"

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


def has_time_limit(item: pytest.Item) -> bool:
    """Tell whether an upstream test fails when the machine is too slow."""
    return hasattr(item.module, "assert_fast") or "monotonic" in item.function.__code__.co_names


def expected_failure(item: pytest.Item) -> pytest.MarkDecorator | None:
    """Return the mark for an upstream test that this system fails with the original too."""
    if sys.platform == "win32" and item.name.startswith("test_parse_negative_timestamp"):
        return pytest.mark.xfail(reason="Windows has no local time for negative timestamps", strict=False)
    if IS_MUSL and item.name == "test_parsing_date_should_fail_using_datetime_strptime_if_locale_is_non_english":
        return pytest.mark.xfail(reason="musl has no translated month names", strict=False)
    if IS_INTEL_MAC and has_time_limit(item):
        return pytest.mark.xfail(
            reason="Intel Macs in CI miss upstream's time limits", raises=AssertionError, strict=False
        )
    return None


def pytest_collection_modifyitems(items: list[pytest.Item]) -> None:
    for item in items:
        if mark := expected_failure(item):
            item.add_marker(mark)
