"""Benchmarks of the port against the original on the same input."""

from __future__ import annotations

import importlib
import subprocess
import sys

import pytest

import oxiport_phonenumbers

original = pytest.importorskip("phonenumbers")

TEXT = "Call me at 650-253-0000 or +44 20 7031 3000 ext. 12 before noon. "
PROSE = "The meeting on 3/10/2011 went well, and all 25 people agreed to meet again in 2012. "


@pytest.fixture(params=[original, oxiport_phonenumbers], ids=["original", "port"])
def module(request):
    return request.param


@pytest.fixture
def number(module):
    return module.parse("+16502530000")


def part(module, name):
    return importlib.import_module(f"{module.__name__}.{name}")


def test_parse(benchmark, module):
    benchmark(module.parse, "+1 650-253-0000")


def test_parse_with_region(benchmark, module):
    benchmark(module.parse, "(650) 253-0000", "US")


def test_is_valid(benchmark, module, number):
    benchmark(module.is_valid_number, number)


def test_is_possible(benchmark, module, number):
    benchmark(module.is_possible_number, number)


def test_number_type(benchmark, module, number):
    benchmark(module.number_type, number)


@pytest.mark.parametrize("style", ["E164", "INTERNATIONAL", "NATIONAL"])
def test_format(benchmark, module, number, style):
    benchmark(module.format_number, number, getattr(module.PhoneNumberFormat, style))


def test_match(benchmark, module):
    benchmark(module.is_number_match, "+16502530000", "(650) 253-0000")


@pytest.mark.parametrize("text", [TEXT * 100, PROSE * 100], ids=["numbers", "prose"])
def test_find(benchmark, module, text):
    benchmark(lambda: list(module.PhoneNumberMatcher(text, "US")))


def test_as_you_type(benchmark, module):
    def type_number():
        formatter = module.AsYouTypeFormatter("US")
        for digit in "6502530000":
            formatter.input_digit(digit)

    benchmark(type_number)


def test_geocoder(benchmark, module, number):
    benchmark(part(module, "geocoder").description_for_number, number, "en")


def test_carrier(benchmark, module):
    benchmark(part(module, "carrier").name_for_number, module.parse("+447912345678"), "en")


def test_timezone(benchmark, module, number):
    benchmark(part(module, "timezone").time_zones_for_number, number)


@pytest.mark.parametrize("name", ["", ".geocoder", ".carrier"])
def test_import(benchmark, module, name):
    command = [sys.executable, "-c", f"import {module.__name__}{name}"]
    benchmark.pedantic(subprocess.run, (command,), {"check": True}, rounds=5)
