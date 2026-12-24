# Compatibility with tinycss2 1.5.1

All 16,968 upstream tests of `tinycss2` 1.5.1 also pass here, unmodified. `tests/upstream/` is a copy of the tests in
the 1.5.1 release, and `tests/upstream/conftest.py` points `import tinycss2` at the port.

Functions, classes, arguments, results, texts and exceptions match `tinycss2` 1.5.1, and so do all attributes of all
nodes.

## Known differences

- **Version.** `__version__` and `VERSION` are the version of the original, `1.5.1`, because programs ask for it.
  `__oxiport_version__` is the version of the port.
- **Programs from other packages.** They import `tinycss2`, which is the original. The README shows how to let that name
  stand for the port.
- **Monkeypatching.** The library notices when a program replaces or adds a function or a class in its modules, replaces
  `__init__`, `_serialize_to` or `type` of a node class, or adds something to a node class or to `BAD_PAIRS`. It then
  does what the original does. It does not notice changes to other packages, such as another `webencodings.ascii_lower`,
  or a pair in `BAD_PAIRS` that takes the place of another one.
- **Python's stack.** With almost no room left on the stack, the original raises `RecursionError` where the port can
  still give a result.
- **Equal strings.** Two equal strings inside the nodes can be one Python object in the original and two here, or the
  other way round. Only `is` and `id()` show it.

`tests/test_differential.py` compares random CSS, and changed lists of nodes, with the original.

## Slower paths

These give the same results using the original Python code:

- `parse_color` and `parse_nth` after the text is split into tokens
- nodes in anything but a `list`, such as a generator, when they are parsed, or anything but a `list` or `tuple` when
  they are written
- strings that are subclasses of `str`, `skip_comments` and `skip_whitespace` that are not `True` or `False`, text with
  half of a surrogate pair, and escapes such as `\d800` that stand for one
- whole numbers with more than 600 digits
- nodes of your own classes, including subclasses of the node classes, and nodes whose attributes have another type than
  usual
- blocks more than 100 levels inside each other when they are written

Everything runs in the original Python code in all interpreters but the first that uses the library, in programs with
subinterpreters such as `mod_wsgi`.
