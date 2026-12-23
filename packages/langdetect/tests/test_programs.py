"""Whole programs: several interpreters, processes and threads."""

from __future__ import annotations

import multiprocessing
import pickle
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from importlib.metadata import version

import pytest

import oxiport_langdetect

WORK = """
import LIB
LIB.DetectorFactory.seed = 0
print(LIB.detect("War doesn't show who's right, just who's left."), LIB.detect_langs("Otec matka syn."))
print(LIB.detect_langs("Привет мир, это проверка " * 300))
for call in [lambda: LIB.detect(""), lambda: LIB.detect(None), lambda: LIB.detect(b"a")]:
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


def run(*arguments: str) -> bytes:
    result = subprocess.run([sys.executable, "-X", "utf8", *arguments], capture_output=True)
    assert result.returncode == 0, result.stderr
    return result.stdout


def test_version():
    code = "import oxiport_langdetect; print(oxiport_langdetect.__oxiport_version__)"
    assert run("-c", code).decode().strip() == version("oxiport-langdetect")


@pytest.mark.parametrize(
    "module",
    [
        "detector",
        "detector_factory",
        "language",
        "lang_detect_exception",
        "utils.ngram",
        "utils.lang_profile",
        "utils.messages",
        "utils.unicode_block",
    ],
)
def test_importing_a_module_first(module: str):
    run("-c", f"import oxiport_langdetect.{module}; import oxiport_langdetect as p; print(p.detect('hello there'))")


@pytest.mark.parametrize("order", ["main other main", "other main other"])
@pytest.mark.parametrize("kind", ["shared", "isolated"])
def test_subinterpreters(kind: str, order: str):
    if (kind, order) == ("isolated", "other main other") and sys.version_info[:2] in ((3, 12), (3, 13)):
        pytest.skip("Python itself crashes in such a program, also if it only imports datetime")
    code = WORK.replace("LIB", "oxiport_langdetect") + "__import__('sys').stdout.flush()"
    first, second, third, rest = run("-c", INTERPRETERS, code, kind, order).split(b"=====")
    assert first.count(b"\n") > 4
    assert first.strip() == second.strip() == third.strip()
    assert not rest.strip()


def test_same_output_as_the_original():
    pytest.importorskip("langdetect")
    ours = run("-c", WORK.replace("LIB", "oxiport_langdetect"))
    assert ours == run("-c", WORK.replace("LIB", "langdetect"))


def seeded(text: str) -> str:
    oxiport_langdetect.DetectorFactory.seed = 0
    return repr(oxiport_langdetect.detect_langs(text))


TEXTS = ["the quick brown fox", "der schnelle braune Fuchs", "быстрая лиса " * 1000, "a b c"] * 10


def test_threads():
    expected = [seeded(text) for text in TEXTS]
    with ThreadPoolExecutor(8) as pool:
        assert list(pool.map(seeded, TEXTS)) == expected
    oxiport_langdetect.DetectorFactory.seed = None


def test_processes():
    expected = [seeded(text) for text in TEXTS[:4]]
    seed = (oxiport_langdetect.DetectorFactory, "seed", 0)
    with multiprocessing.get_context("spawn").Pool(2, initializer=setattr, initargs=seed) as pool:
        results = pool.map_async(oxiport_langdetect.detect_langs, TEXTS[:4]).get(timeout=60)
    assert [repr(result) for result in results] == expected
    oxiport_langdetect.DetectorFactory.seed = None


def test_pickled_results():
    result = oxiport_langdetect.detect_langs("hello there, how are you")
    assert repr(pickle.loads(pickle.dumps(result))) == repr(result)
