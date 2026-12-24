"""Runs the original tests against oxiport_jsbeautifier."""

import importlib
import pkgutil
import sys

import pytest

import oxiport_jsbeautifier

for _module in pkgutil.walk_packages(oxiport_jsbeautifier.__path__, "oxiport_jsbeautifier."):
    importlib.import_module(_module.name)
for _name in [name for name in sys.modules if name.partition(".")[0] == "oxiport_jsbeautifier"]:
    sys.modules["jsbeautifier" + _name.removeprefix("oxiport_jsbeautifier")] = sys.modules[_name]

_FILES = frozenset(
    (
        "tests.py",
        "testindentation.py",
        "testjavascriptobfuscator.py",
        "testmyobfuscate.py",
        "testpacker.py",
        "testurlencode.py",
    )
)


def pytest_collect_file(file_path, parent):
    """The original names its test files in a way that pytest does not look for."""
    return pytest.Module.from_parent(parent, path=file_path) if file_path.name in _FILES else None


def pytest_collection_modifyitems(items):
    reason = "the source release of jsbeautifier 2.0.3 lacks the sample files of this test"
    for item in items:
        if "TestMyObfuscate" in item.nodeid:
            item.add_marker(pytest.mark.skip(reason=reason))
