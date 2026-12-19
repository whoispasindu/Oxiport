"""Compares the port with the original on generated input."""

from __future__ import annotations

import copy
from decimal import Decimal, localcontext

import pytest
from hypothesis import HealthCheck, given, settings
from hypothesis import strategies as st

import oxiport_num2words as port

original = pytest.importorskip("num2words")

LANGUAGES = [lang for lang in original.CONVERTER_CLASSES if lang != "am"]
numbers = st.one_of(
    st.integers(-(10**6), 10**6),
    st.integers(-(10**45), 10**45),
    st.builds(lambda digit, power: digit * 10**power, st.integers(1, 999), st.integers(0, 40)),
    st.floats(),
    st.floats(-1000, 1000).map(lambda number: round(number, 3)),
    st.decimals(-(10**9), 10**9, places=2),
    st.integers(0, 10**12).map(str),
    st.sampled_from([True, -0.0, 1e16, 1e22, Decimal("1E+5"), Decimal("-0"), "", "abc", None]),
)


@pytest.fixture(autouse=True)
def separate_converters(monkeypatch):
    """Keeps state that failed calls leave behind away from the other tests."""
    for module in (original, port):
        monkeypatch.setattr(module, "CONVERTER_CLASSES", copy.deepcopy(module.CONVERTER_CLASSES))


def outcome(module, *args, **kwargs):
    """What a call gives, in a decimal context of its own because Arabic changes the precision."""
    try:
        with localcontext():
            return repr(module.num2words(*args, **kwargs))
    except Exception as error:
        return type(error).__name__, str(error)


@pytest.mark.parametrize("lang", LANGUAGES)
@settings(max_examples=100, deadline=None, suppress_health_check=[HealthCheck.function_scoped_fixture])
@given(number=numbers, to=st.sampled_from(original.CONVERTES_TYPES))
def test_matches_original(lang, number, to):
    expected = outcome(original, number, lang=lang, to=to)
    assert outcome(port, number, lang=lang, to=to) == expected


def test_amharic_raises_where_the_original_never_returns():
    with pytest.raises(NotImplementedError):
        port.num2words(1234567, lang="am")


def test_failed_portuguese_currency_changes_the_converter_like_the_original():
    for module in (original, port):
        with pytest.raises(NotImplementedError):
            module.num2words(1, lang="pt", to="currency", currency="XYZ")
    assert outcome(port, -1, lang="pt", to="currency") == outcome(original, -1, lang="pt", to="currency")
