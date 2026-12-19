"""Runs the unmodified upstream tests against the port."""

from __future__ import annotations

import sys

import pytest

import oxiport_pyphen


@pytest.hookimpl(wrapper=True)
def pytest_make_collect_report(collector):
    original = sys.modules.get("pyphen")
    sys.modules["pyphen"] = oxiport_pyphen
    try:
        report = yield
    finally:
        del sys.modules["pyphen"]
        if original is not None:
            sys.modules["pyphen"] = original
    if isinstance(collector, pytest.Module) and collector.path.name == "test_pyphen.py":
        assert collector.obj.pyphen is oxiport_pyphen
    return report


@pytest.fixture(autouse=True)
def _restore_languages():
    languages = oxiport_pyphen.LANGUAGES.copy()
    yield
    oxiport_pyphen.LANGUAGES.clear()
    oxiport_pyphen.LANGUAGES.update(languages)
