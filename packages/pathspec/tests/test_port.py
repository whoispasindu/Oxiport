"""What the original tests do not cover: which code does the work, odd objects, and changes."""

from __future__ import annotations

import copy
import gc
import pathlib
import pickle
import re
import sys
import threading
import time
import weakref

import pytest

import oxiport_pathspec as port
from oxiport_pathspec import _fast, pathspec, pattern, util
from oxiport_pathspec._backends import agg
from oxiport_pathspec.patterns.gitignore.basic import GitIgnoreBasicPattern
from oxiport_pathspec.patterns.gitignore.spec import GitIgnoreSpecPattern

LINES = ["*.py[co]", "/build/", "!keep.pyc", "docs/**/*.html", "a?c", "# comment", "", "**/tmp", "foo/*", "modules/"]
FILES = ["a.pyc", "x/keep.pyc", "build/x", "x/build/y", "docs/a/b/c.html", "x/abc/d", "tmp", "foo/a/b", "é/modules/😀"]


class Failing:
    """Stands for the original code where only Rust may work."""

    def __call__(self, *arguments):
        raise AssertionError(arguments)


@pytest.fixture(autouse=True)
def simple_backend(monkeypatch):
    """Rust stands for the backend `simple`. The others are used if their packages are installed."""
    monkeypatch.setattr(agg, "_BEST_BACKEND", "simple")


@pytest.fixture
def rust_only(monkeypatch):
    monkeypatch.setattr(pathspec, "_check_file", Failing())


def make(spec, lines=LINES):
    return spec.from_lines("gitignore", lines) if spec is port.PathSpec else spec.from_lines(lines)


def slow(spec, files):
    """The answers of the original code."""
    return [(file, *pathspec._check_file(spec, file, None)) for file in files]


@pytest.mark.parametrize("kind", [port.PathSpec, port.GitIgnoreSpec])
def test_rust_does_the_work(kind, monkeypatch):
    spec = make(kind)
    wanted = slow(spec, FILES)
    monkeypatch.setattr(pathspec, "_check_file", Failing())
    assert [(each.file, each.include, each.index) for each in spec.check_files(FILES)] == wanted
    assert list(spec.match_files(FILES)) == [file for file, include, _ in wanted if include]
    assert list(spec.match_files(iter(FILES), negate=True)) == [file for file, include, _ in wanted if not include]
    assert [spec.match_file(file) for file in FILES] == [bool(include) for _, include, _ in wanted]
    assert spec.check_file(pathlib.PurePosixPath("a.pyc")).include is True


@pytest.mark.parametrize("kind", [GitIgnoreBasicPattern, GitIgnoreSpecPattern])
def test_rust_reads_lines(kind, monkeypatch):
    lines = [*LINES, "!/", "/", "**", "*/", "**/", "a/**/**/b", "[!a]", "[a", "\\#", "a\\ ", " a ", "a//b", "é.\x1c"]
    library = _fast.library
    made = [library.regex(kind, line, kind is GitIgnoreSpecPattern) for line in lines]
    assert None not in made
    monkeypatch.setattr(_fast, "library", _fast.Slow())
    assert made == [kind.pattern_to_regex(line) for line in lines]


@pytest.mark.parametrize("line", ["!", "a\\", "/\\"])
def test_errors(line):
    for kind in (GitIgnoreBasicPattern, GitIgnoreSpecPattern):
        with pytest.raises(ValueError, match="Invalid git pattern") as caught:
            kind(line)
        assert type(caught.value).__name__ == "GitIgnorePatternError"


def test_directories_and_files():
    """A pattern for a directory is weaker than one for a file, also when it comes later."""
    spec = port.GitIgnoreSpec.from_lines(["!a.txt", "dir/"])
    answer = spec.check_file("dir/a.txt")
    assert (answer.include, answer.index) == (False, 0)
    assert port.PathSpec.from_lines("gitignore", ["!a.txt", "dir/"]).check_file("dir/a.txt").index == 1


def test_changed_patterns_are_noticed():
    spec = port.GitIgnoreSpec.from_lines(["*.a", "!b.a"])
    assert spec.match_file("x.a")
    spec.patterns[0].include = False
    assert not spec.match_file("x.a")
    spec.patterns[0].include = True
    spec.patterns[0].regex = re.compile("y")
    assert not spec.match_file("x.a")
    assert spec.match_file("y")
    del spec.patterns[0].regex
    with pytest.raises(AttributeError, match="regex"):
        spec.match_file("y")


def test_changes_while_the_results_are_taken():
    spec = port.PathSpec.from_lines("gitignore", ["*.a"])
    files = ["1.a", "2.a", "3.a", "4.b"]
    results = spec.match_files(files)
    assert next(results) == "1.a"
    files.insert(2, "new.a")
    assert next(results) == "2.a"
    assert next(results) == "new.a"
    spec.patterns[0].include = False
    assert list(results) == []


def test_replaced_classes_and_methods():
    def make_used():
        spec = port.PathSpec.from_lines("gitwildmatch", ["*.a"])
        assert spec.match_file("x.a")
        return spec, spec.patterns[0]

    spec, used = make_used()
    used.match_file = lambda file: None
    assert not spec.match_file("x.a")

    spec, used = make_used()
    used.__class__ = type("Own", (type(used),), {"match_file": lambda self, file: None})
    assert not spec.match_file("x.a")

    spec, used = make_used()
    own = type("Own", (type(spec._backend),), {"match_file": lambda self, file: (False, None)})
    spec._backend.__class__ = own
    assert not spec.match_file("x.a")


def test_replaced_attribute_of_a_class(monkeypatch):
    spec = port.PathSpec.from_lines("gitignore", ["*.a"])
    assert spec.match_file("x.a")
    monkeypatch.setattr(GitIgnoreBasicPattern, "include", property(lambda self: False))
    assert not spec.match_file("x.a")


def test_other_base_classes_see_the_attributes():
    log = []

    class Other:
        def __setattr__(self, name, value):
            log.append(name)
            super().__setattr__(name, value)

    class Own(port.RegexPattern, Other):
        pass

    Own("a")
    assert log == ["include", "pattern", "regex"]


def test_unfinished_objects():
    spec = port.PathSpec.from_lines("gitignore", ["b", "a"])
    del spec.patterns[0].include
    assert spec.match_file("a")
    with pytest.raises(AttributeError, match="include"):
        spec.match_file("b")
    with pytest.raises(TypeError):
        port.PathSpec.__new__(port.PathSpec).match_file(5)


def test_added_patterns():
    spec = port.PathSpec.from_lines("gitignore", ["*.a"])
    assert not spec.match_file("x.b")
    spec += port.PathSpec.from_lines("gitignore", ["*.b"])
    assert spec.match_file("x.b")
    spec._backend._patterns.pop()
    assert not spec.match_file("x.a")
    spec._backend._patterns[0] = (7, GitIgnoreBasicPattern("c"))
    assert spec.check_file("c").index == 7


def test_exchanged_patterns():
    """No pattern changes here, only the list of them."""
    spec = port.PathSpec.from_lines("gitignore", ["*.a", "!*.a"])
    assert not spec.match_file("x.a")
    spec._backend._patterns.reverse()
    assert spec.match_file("x.a")


def test_replaced_functions(monkeypatch):
    spec = port.PathSpec.from_lines("gitignore", ["*.a"])
    assert spec.match_file("x.a")
    with monkeypatch.context() as patch:
        patch.setattr(pathspec, "normalize_file", lambda file, separators: "other")
        assert not spec.match_file("x.a")
    with monkeypatch.context() as patch:
        patch.setattr(pattern.RegexPattern, "match_file", lambda self, file: None)
        assert not spec.match_file("x.a")
    with monkeypatch.context() as patch:
        patch.setattr(GitIgnoreBasicPattern, "match_file", lambda self, file: None, raising=False)
        assert not spec.match_file("x.a")
    with monkeypatch.context() as patch:
        patch.setattr(type(spec._backend), "match_file", lambda self, file: (None, None))
        assert not spec.match_file("x.a")
    with monkeypatch.context() as patch:
        patch.setattr(spec._backend, "match_file", lambda file: (None, None))
        assert not spec.match_file("x.a")
    with monkeypatch.context() as patch:
        patch.setattr(util, "NORMALIZE_PATH_SEPS", [":"])
        assert port.PathSpec.from_lines("gitignore", ["/a/b"]).match_file("a:b")
    assert spec.match_file("x.a")


def test_warnings_change_nothing(rust_only):
    """Python keeps warnings in the module that they come from."""
    with pytest.warns(FutureWarning):
        spec = port.PathSpec.from_lines("gitignore", ["[[a]", "*.a"])
    assert "__warningregistry__" in vars(pattern)
    assert spec.match_file("x.a")


def test_changed_separators(monkeypatch):
    spec = port.PathSpec.from_lines("gitignore", ["/a/b"])
    assert not spec.match_file("a:b")
    monkeypatch.setattr(util, "NORMALIZE_PATH_SEPS", util.NORMALIZE_PATH_SEPS)
    util.NORMALIZE_PATH_SEPS.append(":")
    try:
        assert spec.match_file("a:b")
    finally:
        util.NORMALIZE_PATH_SEPS.pop()
    assert spec.match_file("a:b", (":",))
    assert spec.match_file("a:b", {":"})
    assert not spec.match_file("a\\b", ())


def test_replaced_reading(monkeypatch):
    monkeypatch.setattr(GitIgnoreBasicPattern, "_translate_segment_glob", staticmethod(lambda part, error: "x"))
    assert GitIgnoreBasicPattern("a").regex.pattern == "^(?:.+/)?x(?:/|$)"
    monkeypatch.undo()
    assert GitIgnoreBasicPattern("a").regex.pattern == "^(?:.+/)?a(?:/|$)"


def test_own_classes():
    class Reverse(GitIgnoreBasicPattern):
        def match_file(self, file):
            return super().match_file(file[::-1])

    class Own(port.Pattern):
        def match_file(self, file):
            return file == "x" or None

    assert port.PathSpec([Reverse("ab")]).match_file("ba")
    assert port.PathSpec([Own(True)]).match_file("x")
    assert port.PathSpec([port.RegexPattern(re.compile("X", re.I), True)]).match_file("axa")
    assert port.PathSpec([port.RegexPattern(b"x")]).patterns[0].include
    with pytest.raises(TypeError, match="bytes pattern"):
        port.PathSpec([port.RegexPattern(b"x")]).match_file("x")


def test_odd_files():
    spec = port.PathSpec.from_lines("gitignore", ["*.a"])
    assert not spec.match_file("")
    assert spec.match_file("x\n.a")
    assert spec.match_file("\udc80.a")
    assert port.PathSpec.from_lines("gitignore", ["a"]).match_file("a\n")
    for file in (b"x.a", 5, None):
        with pytest.raises(TypeError):
            spec.match_file(file)
        with pytest.raises(TypeError):
            list(spec.match_files([file]))


def test_errors_in_the_files():
    spec = port.PathSpec.from_lines("gitignore", ["*.a"])

    def files():
        yield "1.a"
        raise KeyError("own")

    results = spec.match_files(files())
    assert next(results) == "1.a"
    with pytest.raises(KeyError, match="own"):
        next(results)

    class Stop(port.Pattern):
        def match_file(self, file):
            raise StopIteration

    with pytest.raises(RuntimeError, match="generator raised StopIteration"):
        list(port.PathSpec([Stop(True)]).match_files(["a"]))

    class Negate:
        def __bool__(self):
            raise StopIteration

    with pytest.raises(RuntimeError, match="generator raised StopIteration"):
        list(spec.match_files(["a"], negate=Negate()))


def test_results_are_generators():
    spec = port.PathSpec.from_lines("gitignore", ["*.a"])
    for results in (spec.match_files(["1.a"]), spec.check_files(["1.a"])):
        assert type(results).__name__ == "generator"
        next(results)
        results.close()


def test_copies():
    spec = port.GitIgnoreSpec.from_lines(LINES)
    spec.match_file("a")
    assert vars(spec).keys() == {"_backend", "_backend_name", "patterns"}
    assert vars(spec._backend).keys() == {"_is_reversed", "_patterns"}
    for other in (copy.deepcopy(spec), pickle.loads(pickle.dumps(spec)), copy.copy(spec)):
        assert other == spec
        assert list(other.match_files(FILES)) == list(spec.match_files(FILES))


def test_specs_are_freed():
    spec = port.PathSpec.from_lines("gitignore", ["*.a"])
    spec.match_file("x")
    kept = [weakref.ref(each) for each in (spec, spec._backend)]
    del spec
    gc.collect()
    assert [each() for each in kept] == [None, None]


def test_many_stars_are_quick():
    """The time must not grow with the number of ways to place the stars."""
    spec = port.PathSpec.from_lines("gitignore", ["**/a/" * 12 + "b"])
    text = "a/" * 60 + "c"
    start = time.perf_counter()
    assert not spec.match_file(text)
    assert time.perf_counter() - start < 5


def test_threads():
    spec = port.GitIgnoreSpec.from_lines(LINES)
    wanted = list(spec.match_files(FILES))
    results = []
    threads = [
        threading.Thread(target=lambda: results.append([list(spec.match_files(FILES)) for _ in range(200)]))
        for _ in range(4)
    ]
    for thread in threads:
        thread.start()
    for thread in threads:
        thread.join()
    assert results == [[wanted] * 200] * 4


def test_references_are_not_lost():
    spec = port.GitIgnoreSpec.from_lines(["*.a"])
    file = "".join(["x", ".a"])
    spec.match_file(file)
    before = sys.getrefcount(file), sys.getrefcount(spec.patterns[0])
    for _ in range(100):
        spec.match_file(file)
        list(spec.match_files([file]))
    assert (sys.getrefcount(file), sys.getrefcount(spec.patterns[0])) == before
