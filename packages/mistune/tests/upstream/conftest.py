"""Runs the original tests against oxiport_mistune."""

import importlib
import pathlib
import pkgutil
import sys

import oxiport_mistune
import pytest

_HERE = pathlib.Path(__file__).parent

for _module in pkgutil.walk_packages(oxiport_mistune.__path__, "oxiport_mistune."):
    importlib.import_module(_module.name)
for _name in [name for name in sys.modules if name.partition(".")[0] == "oxiport_mistune"]:
    sys.modules[_name.removeprefix("oxiport_")] = sys.modules[_name]
sys.path.insert(0, str(_HERE))


@pytest.fixture(autouse=True)
def _in_the_original_folder(monkeypatch):
    """One test reads the `pyproject.toml` of the original."""
    monkeypatch.chdir(_HERE)


def pytest_collection_modifyitems(items):
    """The original turns warnings into errors."""
    for item in items:
        if _HERE in item.path.parents:
            item.add_marker(pytest.mark.filterwarnings("error"))
