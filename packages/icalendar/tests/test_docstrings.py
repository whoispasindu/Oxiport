"""Run the examples in the port's docstrings, as upstream does in test_with_doctest.py."""

from __future__ import annotations

import doctest
import importlib
import pkgutil
from typing import Any

import icalendar
import pytest
from icalendar.tests.conftest import *  # noqa: F403

import oxiport_icalendar

MODULES = [
    module.name
    for module in pkgutil.walk_packages(oxiport_icalendar.__path__, "oxiport_icalendar.")
    if not module.name.endswith("._core")
]


@pytest.mark.parametrize("name", MODULES)
def test_docstring_examples(name: str, env_for_doctest: dict[str, Any]) -> None:
    icalendar.use_zoneinfo()
    result = doctest.testmod(importlib.import_module(name), globs=env_for_doctest)
    assert result.failed == 0
