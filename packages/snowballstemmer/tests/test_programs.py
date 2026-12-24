"""Whole programs: several interpreters, PyStemmer and Ctrl+C."""

from __future__ import annotations

import subprocess
import sys
from importlib.metadata import version

import pytest

import oxiport_snowballstemmer

WORK = """
import LIB
for language in ["english", "french", "dutch_porter", "tamil"]:
    stemmer = LIB.stemmer(language)
    print(ascii(stemmer.stemWords("cats running continuation mangeraient".split())), stemmer.stemWord("jumping"))
    print(sorted(vars(stemmer).items()))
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

PYSTEMMER = """
def algorithms():
    return ["from PyStemmer"]


class Stemmer:
    def __init__(self, language):
        self.language = language
"""

INTERRUPTED = """
import _thread
import threading
import time

import oxiport_snowballstemmer

stemmer = oxiport_snowballstemmer.stemmer("english")
words = ["generously"] * 6_000_000
start = time.perf_counter()
stemmer.stemWords(words[:1_000_000])
whole = 6 * (time.perf_counter() - start)
threading.Timer(whole / 10, _thread.interrupt_main).start()
start = time.perf_counter()
try:
    stemmer.stemWords(words)
except KeyboardInterrupt:
    print((time.perf_counter() - start) / whole)
"""


def run(*arguments: str) -> bytes:
    result = subprocess.run([sys.executable, "-X", "utf8", *arguments], capture_output=True)
    assert result.returncode == 0, result.stderr
    return result.stdout


def test_version():
    assert oxiport_snowballstemmer.__oxiport_version__ == version("oxiport-snowballstemmer")


@pytest.mark.parametrize("order", ["main other main", "other main other"])
@pytest.mark.parametrize("kind", ["shared", "isolated"])
def test_subinterpreters(kind: str, order: str):
    if (kind, order) == ("isolated", "other main other") and sys.version_info[:2] in ((3, 12), (3, 13)):
        pytest.skip("Python itself crashes in such a program, also if it only imports datetime")
    code = WORK.replace("LIB", "oxiport_snowballstemmer") + "__import__('sys').stdout.flush()"
    first, second, third, rest = run("-c", INTERPRETERS, code, kind, order).split(b"=====")
    assert first.count(b"\n") == 8
    assert first.strip() == second.strip() == third.strip()
    assert not rest.strip()


def test_same_output_as_the_original():
    pytest.importorskip("snowballstemmer")
    ours = run("-c", WORK.replace("LIB", "oxiport_snowballstemmer"))
    assert ours == run("-c", WORK.replace("LIB", "snowballstemmer"))


def test_pystemmer_does_the_work(tmp_path):
    (tmp_path / "Stemmer.py").write_text(PYSTEMMER, encoding="utf-8")
    code = (
        f"import sys; sys.path.insert(0, {str(tmp_path)!r}); import oxiport_snowballstemmer as s\n"
        "print(s.algorithms(), type(s.stemmer('x')).__module__)\n"
        "from oxiport_snowballstemmer.english_stemmer import EnglishStemmer\n"
        "print(EnglishStemmer().stemWords(['cats']))"
    )
    assert run("-c", code).decode().splitlines() == ["['from PyStemmer'] Stemmer", "['cat']"]


def test_ctrl_c():
    share = run("-c", INTERRUPTED)
    assert share, "the work was done before the interrupt"
    assert float(share) < 0.6


def test_other_interpreters_do_not_get_the_rust_code():
    code = "from oxiport_snowballstemmer import _live; print(_live._core.__name__, flush=True)"
    printed = run("-c", INTERPRETERS, code, "shared", "main other main").decode().split()
    names = [word.rpartition(".")[2] for word in printed if word != "====="]
    assert names == ["_core", "_plain", "_core"]
