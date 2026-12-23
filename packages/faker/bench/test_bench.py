"""Benchmarks of the port against the original with the same seed."""

from __future__ import annotations

import subprocess
import sys

import pytest

import oxiport_faker

original = pytest.importorskip("faker")

CASES = {
    "name": 1000,
    "first_name": 1000,
    "address": 500,
    "city": 1000,
    "company": 1000,
    "phone_number": 500,
    "email": 500,
    "profile": 50,
    "word": 1000,
    "sentence": 1000,
    "text": 200,
    "numerify": 1000,
    "bothify": 500,
    "credit_card_number": 200,
    "random_int": 1000,
    "date": 500,
    "ipv4": 200,
}


@pytest.fixture(params=[original, oxiport_faker], ids=["original", "port"])
def library(request):
    return request.param


def call_many(function, times):
    for _ in range(times):
        function()


@pytest.mark.parametrize("method", CASES)
def test_calls(benchmark, library, method):
    fake = library.Faker()
    fake.seed_instance(0)
    benchmark(call_many, getattr(fake, method), CASES[method])


def test_new_german_generator(benchmark, library):
    benchmark(library.Faker, "de_DE")


def test_import(benchmark, library):
    command = [sys.executable, "-c", f"import {library.__name__}"]
    benchmark.pedantic(subprocess.run, args=(command,), kwargs={"check": True}, rounds=20, warmup_rounds=2)
