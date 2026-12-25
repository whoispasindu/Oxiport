"""Connects the Python code to the Rust code."""

from __future__ import annotations

import sys

from ._guard import is_same

MODULES = (
    "pathspec",
    "util",
    "pattern",
    "_backends.simple.pathspec",
    "_backends.simple.gitignore",
    "patterns.gitignore.base",
    "patterns.gitignore.spec",
)


class Slow:
    """Does what the Rust code does where it can not be used. `slow` is the original code for one file."""

    def regex(self, cls, pattern, is_spec):
        return None

    def is_match(self, spec, file, separators, slow):
        return bool(slow(spec, file, separators)[0])

    def check(self, spec, file, separators, slow):
        return slow(spec, file, separators)

    def matches(self, spec, files, separators, negate, slow):
        for file in files:
            include = slow(spec, file, separators)[0]
            if negate:
                include = not include
            if include:
                yield file

    def answers(self, spec, files, separators, slow):
        for file in files:
            yield (file, *slow(spec, file, separators))


library: object = Slow()
__oxiport_version__ = "0.1.0"


def start() -> None:
    """Get ready, when the library is loaded completely."""
    global library, __oxiport_version__
    try:
        from . import _core
    except ImportError as error:
        if "subinterpreter" not in str(error):
            raise
        return
    __oxiport_version__ = _core.__version__
    if not _core.is_home():
        return
    names = [vars(sys.modules[f"{__package__}.{name}"]) for name in MODULES]
    _, util, pattern, simple, git, _, spec = names
    basic = sys.modules[f"{__package__}.patterns.gitignore.basic"].GitIgnoreBasicPattern
    wild = sys.modules[f"{__package__}.patterns.gitwildmatch"].GitWildMatchPattern
    pathlib = util["pathlib"]
    paths = [pathlib.PurePosixPath, pathlib.PureWindowsPath, pathlib.PosixPath, pathlib.WindowsPath]
    backends = [simple["SimplePsBackend"], git["SimpleGiBackend"]]
    patterns = [spec["GitIgnoreSpecPattern"], wild, basic, pattern["RegexPattern"]]
    library = _core.Library(names, backends, patterns, paths, is_same)
