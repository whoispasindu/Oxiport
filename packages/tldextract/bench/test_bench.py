"""Benchmarks of the port against the original on the same input."""

from __future__ import annotations

import subprocess
import sys

import pytest

import oxiport_tldextract

original = pytest.importorskip("tldextract")

HOSTS = {
    "ordinary": "http://forums.news{}.cnn.com/a/b?c=d",
    "long": "https://user:pw@www.shop{}.example.co.uk:8080/a/rather/long/path?with=some&more=text#part",
    "bare": "site{}.org",
    "chinese": "http://www.食狮{}.公司.cn/",
    "punycode": "http://www{}.xn--85x722f.xn--55qx5d.cn/",
    "wildcard": "http://a.shop{}.example.ck/",
    "unknown": "http://server{}.localdomain/",
}
CASES = {name: [pattern.format(i) for i in range(1000)] for name, pattern in HOSTS.items()}
CASES["ipv4"] = [f"http://10.0.{i // 250}.{i % 250}/" for i in range(1000)]
CASES["ipv6"] = [f"http://[2001:db8::{i:x}]/" for i in range(1000)]
RUN = "import {0}; {0}.TLDExtract(cache_dir=None, suffix_list_urls=())('a.com')"


@pytest.fixture(params=[original, oxiport_tldextract], ids=["original", "port"])
def module(request):
    return request.param


@pytest.fixture
def tool(module):
    found = module.TLDExtract(cache_dir=None, suffix_list_urls=())
    found("a.com")
    return found


def call_each(function, values):
    for value in values:
        function(value)


@pytest.mark.parametrize("name", CASES)
def test_urls(benchmark, tool, name):
    benchmark(call_each, tool, CASES[name])


def test_private_suffixes(benchmark, tool):
    tool.include_psl_private_domains = True
    benchmark(call_each, tool, [f"http://www.site{i}.blogspot.com/" for i in range(1000)])


def test_first_call(benchmark, module):
    def first_call():
        module.TLDExtract(cache_dir=None, suffix_list_urls=())("a.com")

    benchmark(first_call)


def test_import(benchmark, module):
    command = [sys.executable, "-c", f"import {module.__name__}"]
    benchmark.pedantic(subprocess.run, args=(command,), kwargs={"check": True}, rounds=20, warmup_rounds=2)


def test_program(benchmark, module):
    command = [sys.executable, "-c", RUN.format(module.__name__)]
    benchmark.pedantic(subprocess.run, args=(command,), kwargs={"check": True}, rounds=20, warmup_rounds=2)
