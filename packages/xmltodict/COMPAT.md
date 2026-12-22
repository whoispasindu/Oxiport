# Compatibility with xmltodict 1.1.1

All 329 upstream tests of `xmltodict` 1.1.1 also pass here, unmodified. `tests/upstream/` is an unmodified copy of the
tests in the 1.1.1 release. `tests/conftest.py` points `import xmltodict` at the port. Functions, arguments, results,
exceptions, error messages and the order in which your own functions are called match `xmltodict` 1.1.1.

Rust reads only documents that are certainly well formed. Everything else goes to Python's own XML parser, expat, as in
the original, so mistakes in a document give the same errors with the same positions.

## Known differences

- **Version.** The original has no `__version__`. `__oxiport_version__` is the version of the port.
- **Monkeypatching.** The library notices when a program replaces its functions or classes, or the functions of
  `xml.sax.saxutils` that it uses, and then does what the original does. It does not notice changes that go around normal
  assignment, such as `vars(module)["name"] = value`.
- **Recursion limit.** Dictionaries up to 150 levels deep can be written even if the program has set a recursion limit that
  is too low for the original.
- **Shared names.** Attribute names that occur several times in a document are the same string object in the result. The
  original makes a new one each time. This saves memory, and also makes the output of `pickle` shorter.
- **Other threads.** Other Python threads get their turn regularly, but less often than with the original.
- **Memory.** Files are read as a whole and written as a whole, so this takes memory for the size of the file on top of
  the dictionary. From 1 GB on, the original Python code works piece by piece.

`tests/test_differential.py` compares random documents, dictionaries and options with the original, and
`tests/test_rare.py` compares rare cases.

## Slower paths

These give the same results using the original Python code, so they run at about the original's speed.

When reading:

- generators, and files that are not plain files on disk or `io.BytesIO`, such as `gzip.GzipFile` and network responses
- files read item by item with `item_depth`, which keeps memory use low; the same documents as `str` or `bytes` are read
  in Rust
- documents that declare entities or attributes in their document type, encodings other than UTF-8, and names with rare
  letters
- `dict_constructor` other than `dict` and `collections.OrderedDict`, and an `expat` module of your own

When writing:

- `preprocessor`, `namespaces` and `expand_iter`
- dictionaries that contain anything but `dict`, `OrderedDict`, `defaultdict`, `list`, `tuple`, `str`, `int`, `float`,
  `bool`, `None`, `bytes` in UTF-8, `Decimal` and `date`, for example `datetime` or objects of your own classes
- dictionaries more than 150 levels deep
- output to files that are not in UTF-8, and to objects of your own classes

Everything runs in the original Python code while a program has a function or class of the library replaced, and in all
interpreters but the first that uses the library, in programs with subinterpreters such as `mod_wsgi`.

With `postprocessor`, `item_callback`, or a function as `force_list` or `force_cdata`, Rust reads the document and calls
your functions, so the gain is smaller.
