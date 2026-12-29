"""Only differential tests need the original library."""

from pathlib import Path

import pytest

import oxiport_xlrd as port


@pytest.fixture(scope="session")
def original():
    return pytest.importorskip("xlrd")


def pytest_collection_modifyitems(items):
    """xlrd looks for the early worksheet at byte zero in a contiguous OLE2 file."""
    for item in items:
        if item.path != Path(__file__).with_name("test_port.py") or getattr(item, "originalname", "") != "test_early":
            continue
        params = item.callspec.params
        if params["container"] is False and params["version"] < 50:
            item.add_marker(
                pytest.mark.xfail(raises=port.XLRDError, strict=True, reason="xlrd ignores the OLE2 offset")
            )
