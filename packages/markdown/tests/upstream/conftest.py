"""Runs the original tests against oxiport_markdown."""

import importlib
import pkgutil
import sys

import oxiport_markdown

for _module in pkgutil.walk_packages(oxiport_markdown.__path__, "oxiport_markdown."):
    if not _module.name.endswith("__main__"):
        importlib.import_module(_module.name)
for _name in [name for name in sys.modules if name.partition(".")[0] == "oxiport_markdown"]:
    sys.modules["markdown" + _name.removeprefix("oxiport_markdown")] = sys.modules[_name]


def pytest_pycollect_makeitem(name):
    """The original has a function that only unittest calls, and pytest warns about the class for it."""
    return [] if name == "TestSuite" else None
