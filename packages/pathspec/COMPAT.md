# Compatibility with pathspec 1.1.1

All 473 upstream tests of `pathspec` 1.1.1 also pass here, unmodified. `tests/upstream/` is a copy of the tests in the 1.1.1
release, and `tests/upstream/conftest.py` points `import pathspec` at the port. 276 of them need the optional packages
`hyperscan` and `google-re2`, and 14 need a system that allows symbolic links. They are skipped where these are missing.

Classes, functions, arguments, results and exceptions match `pathspec` 1.1.1, and so do the regular expressions of the
patterns.

## Known differences

- **Version.** `__version__` is the version of the original, `1.1.1`. `__oxiport_version__` is the version of the port.
- **Programs from other packages.** They import `pathspec`, which is the original. The README shows how to let that name stand
  for the port.
- **Patterns.** `Pattern` has the methods `__setattr__` and `__delattr__`, so that the port notices when a program changes a
  pattern. It does not notice changes that go around them, such as `object.__setattr__(pattern, "include", False)`.
- **Monkeypatching.** The library notices when a program replaces the functions, constants and methods that it uses itself, and
  then does what the original does. It does not notice changes to Python itself, such as another `os.fspath`.
- **Patterns that refer to their own spec.** Python never frees a spec if one of its patterns has a reference back to it, such as
  `spec.patterns[0].owner = spec`, and the spec was used.
- **Many `**` in one pattern.** The time that a pattern such as `**/a/**/a/**/a/b` needs grows much slower with the length of the
  path than in the original.

`tests/test_differential.py` compares random patterns and files with the original.

## Slower paths

These give the same results using the original Python code:

- the backends `re2` and `hyperscan`, which are also used if their packages are installed and no backend is given
- regular expressions of your own, and sets such as `[!a]` that a slash fits too. Only these patterns are slower
- your own classes of patterns or backends, including subclasses
- paths with a line break or half of a surrogate pair, and paths that are not a `str` or an object of `pathlib`
- `separators` in anything but a `list` or `tuple`

Everything runs in the original Python code in all interpreters but the first that uses the library, in programs with
subinterpreters such as `mod_wsgi`.
