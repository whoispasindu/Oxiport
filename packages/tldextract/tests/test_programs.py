"""Whole programs: the command, what an import loads, and several interpreters."""

from __future__ import annotations

import subprocess
import sys
from importlib.metadata import version

import pytest

WORK = """
import LIB
tool = LIB.TLDExtract(cache_dir=None, suffix_list_urls=())
for url in ["http://forums.bbc.co.uk/", "a.xn--p1ai", "食狮.公司.cn", "1.2.3.4", "[::1]", "x.y.ck", "localhost"]:
    print(tool(url), tool(url, include_psl_private_domains=True).reverse_domain_name)
for call in [lambda: tool(1), lambda: LIB.TLDExtract(None, (), False)]:
    try:
        call()
    except Exception as error:
        print(type(error).__name__, error)
"""

INTERPRETERS = """
import sys
try:
    import _interpreters as interpreters
except ImportError:
    import _xxsubinterpreters as interpreters

def create(kind):
    if kind == "isolated":
        return interpreters.create()
    try:
        return interpreters.create("legacy")
    except TypeError:
        return interpreters.create(isolated=False)

code, kind, order = sys.argv[1:]
for place in order.split():
    if place == "main":
        exec(code, {"__name__": "__main__"})
    else:
        interpreters.run_string(create(kind), code)
    print("=====", flush=True)
"""

LOADED = """
import sys
import oxiport_tldextract as tldextract
slow = ["requests", "filelock", "idna", "requests_file"]
print([name for name in slow if name in sys.modules])
tool = tldextract.TLDExtract(cache_dir=None, suffix_list_urls=())
print(tool("a.co.uk").suffix, [name for name in slow if name in sys.modules])
print(tool("a.xn--p1ai").suffix, [name for name in slow if name in sys.modules])
"""


def run(*arguments: str) -> str:
    result = subprocess.run([sys.executable, "-X", "utf8", *arguments], capture_output=True)
    assert result.returncode == 0, result.stderr
    return result.stdout.decode("utf-8").replace("\r\n", "\n")


def test_version():
    code = "import oxiport_tldextract; print(oxiport_tldextract.__oxiport_version__, oxiport_tldextract.__version__)"
    assert run("-c", code).split() == [version("oxiport-tldextract"), "5.4.0"]


def test_command(tmp_path):
    rules = tmp_path / "rules.dat"
    rules.write_text("foo.bar\n", encoding="utf-8")
    options = ["--suffix_list_url", str(rules), "-c", str(tmp_path / "cache")]
    assert run("-m", "oxiport_tldextract", *options, "a.b.foo.bar", "a.com") == "a b foo.bar\na com \n"
    assert run("-m", "oxiport_tldextract", "--version") == "tldextract 5.4.0\n"


def test_loads_other_libraries_when_needed():
    assert run("-c", LOADED).splitlines() == ["[]", "co.uk []", "xn--p1ai ['idna']"]


@pytest.mark.parametrize("order", ["main other main", "other main other"])
@pytest.mark.parametrize("kind", ["shared", "isolated"])
def test_subinterpreters(kind: str, order: str):
    code = WORK.replace("LIB", "oxiport_tldextract") + "__import__('sys').stdout.flush()"
    first, second, third, rest = run("-c", INTERPRETERS, code, kind, order).split("=====")
    assert first.count("\n") > 8
    assert first.strip() == second.strip() == third.strip()
    assert not rest.strip()


def test_same_output_as_the_original():
    pytest.importorskip("tldextract")
    ours = run("-c", WORK.replace("LIB", "oxiport_tldextract"))
    assert ours == run("-c", WORK.replace("LIB", "tldextract"))
