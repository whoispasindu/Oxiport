# Compatibility with tomlkit 0.15.3

All 1,482 upstream tests of `tomlkit` 0.15.3 also pass here, unmodified. `tests/upstream/tests/` is a copy of the tests in
the 0.15.3 release, and `tests/upstream/conftest.py` points `import tomlkit` at the port. Of the `toml-test` project, which
the release has inside its tests, only the test files and the license are there, because the tests use nothing else.

Functions, classes, arguments, results, texts and exceptions match `tomlkit` 0.15.3. So do the private attributes of all
objects and which objects are shared.

## Known differences

- **Version.** `__version__` is the version of the original, `0.15.3`, because programs ask for it.
  `__oxiport_version__` is the version of the port.
- **Programs from other packages.** They import `tomlkit`, which is the original. The README shows how to let that name
  stand for the port.
- **Monkeypatching.** The library notices when a program replaces something in its classes and modules or changes a
  dictionary in them, and then does what the original does. It does not notice changes to the standard library, such as
  another `datetime` class.
- **Time zones of your own.** If `dumps` meets a value that Rust can not write after a `datetime` with a `tzinfo` class of
  your own, it asks that class for its offset twice. The results are the same.
- **Equal strings.** Two equal strings inside the objects can be one Python object in the original and two here, or the
  other way round. Only `is` and `id()` show it.

`tests/test_differential.py` compares random documents, changes to them and dictionaries with the original.

## Slower paths

These give the same results using the original Python code:

- documents with an error, so that the exception is the same
- strings that are subclasses of `str`, bytes that are not UTF-8, and text with half of a surrogate pair
- tables, arrays and keys more than 40 levels inside each other, counted together
- whole numbers with more than 600 digits
- a table that adds to an array of tables which a header before it has made, and a few more unusual orders of headers
- `dumps` of anything but `dict`, `list`, `tuple`, `str`, `int`, `float`, `bool`, `date`, `time` and `datetime`: subclasses
  of them, items of this library inside a dictionary, and values for functions given to `register_encoder`
- `as_string` and `unwrap` of small documents, and of documents with objects of classes that are not from this library
- all changes to a document
- calls with fewer than about 400 levels left on Python's stack

Many keys that begin with the same name inside a table, such as `a.b = 1` and `a.c = 2`, take more time for each new key, as
in the original.

Everything runs in the original Python code in all interpreters but the first that uses the library, in programs with
subinterpreters such as `mod_wsgi`.
