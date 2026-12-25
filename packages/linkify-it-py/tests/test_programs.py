"""Whole programs: versions, the name `linkify_it`, several interpreters and Ctrl+C."""

from __future__ import annotations

import importlib
import subprocess
import sys
from importlib.metadata import version

import pytest

import oxiport_linkify_it

WORK = """
import oxiport_linkify_it as port
linkify = port.LinkifyIt()
text = "see http://a.com/x, b@c.de and www.d.org"
print(linkify.test(text), [found.url for found in linkify.match(text)])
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

INTERRUPT = """
import _thread, threading, time
import oxiport_linkify_it as port

linkify = port.LinkifyIt()
text = "http://a.com/b, c@d.com www.e.org " * 30_000
started = time.monotonic()
linkify.match(text)
whole = time.monotonic() - started
timer = threading.Timer(whole / 4, _thread.interrupt_main)
timer.start()
try:
    linkify.match(text)
    for _ in range(1000):
        time.sleep(0.01)
    print("lost")
except KeyboardInterrupt:
    print("stopped")
"""


def run(*arguments: str) -> bytes:
    result = subprocess.run([sys.executable, "-X", "utf8", *arguments], capture_output=True, check=False, timeout=300)
    assert result.returncode == 0, result.stderr
    return result.stdout


def test_versions():
    assert oxiport_linkify_it.__version__ == "2.2.3"
    assert oxiport_linkify_it.__oxiport_version__ == version("oxiport-linkify-it-py")
    assert importlib.import_module("oxiport_linkify_it._core").__version__ == oxiport_linkify_it.__oxiport_version__


def test_the_original_is_not_imported():
    code = "import sys, oxiport_linkify_it; print([name for name in sys.modules if name.startswith('linkify_it')])"
    assert run("-c", code).strip() == b"[]"


def test_ctrl_c():
    assert run("-c", INTERRUPT).strip() == b"stopped"


@pytest.mark.parametrize("order", ["main other main", "other main other"])
@pytest.mark.parametrize("kind", ["shared", "isolated"])
def test_subinterpreters(kind: str, order: str):
    if (kind, order) == ("isolated", "other main other") and sys.version_info[:2] in ((3, 12), (3, 13)):
        pytest.skip("Python itself crashes in such a program, also if it only imports the original")
    code = WORK + "__import__('sys').stdout.flush()"
    first, second, third, rest = run("-c", INTERPRETERS, code, kind, order).split(b"=====")
    assert first.startswith(b"True")
    assert first.strip() == second.strip() == third.strip()
    assert not rest.strip()
