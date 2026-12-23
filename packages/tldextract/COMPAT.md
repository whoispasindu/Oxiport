# Compatibility with tldextract 5.4.0

All 92 upstream tests of `tldextract` 5.4.0 that test the library also pass here, unmodified. `tests/upstream/` is an
unmodified copy of the tests in the 5.4.0 release, without `test_release.py`, which tests a script that only tldextract's
own repository has. `tests/conftest.py` points `import tldextract` at the port. Functions, arguments, results, exceptions,
error messages, the cache folder and its files match `tldextract` 5.4.0.

## Known differences

- **Version.** `__version__` is the original's version, `5.4.0`. `__oxiport_version__` is the version of the port.
- **Command.** The command is `oxiport-tldextract`, so that both libraries can be installed together.
- **Loading.** `requests`, `requests-file`, `filelock` and `idna` load when they are first needed, not during the import.
  Type hints that mention `requests` are therefore text, which `typing.get_type_hints` turns into the class.
- **Monkeypatching.** The library notices when a program replaces something in its modules, classes or objects, and then does
  what the original does. It does not notice changes that go around normal assignment, such as
  `vars(module)["name"] = value`, or changes inside its private tables, such as `scheme_chars_set.add("_")`.

`tests/test_differential.py` compares random URLs and random lists of suffixes with the original.

## Slower paths

These give the same results using the original Python code, so they run at about the original's speed:

- URLs that are not plain `str`, and results of `urllib.parse` in the part that takes their host
- hosts in brackets that are not plain IPv6 addresses, such as `[::1.2.3.4]`, and text that is not valid Unicode
- names that start with `xn--` and cannot be valid, or a list of suffixes that itself has names with `xn--`
- objects whose private tables a program has asked for or changed
