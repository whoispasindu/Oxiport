# Compatibility with jsonschema 4.26.0

All upstream tests of `jsonschema` 4.26.0 also pass here, unmodified. `tests/upstream/jsonschema/tests/` is an unmodified
copy of the tests in the 4.26.0 release, `tests/upstream/json/` holds the parts of the JSON Schema Test Suite that they
use, and `tests/conftest.py` makes `import jsonschema` give the port. On Windows with Python 3.14 or newer, the test
`test_it_retrieves_local_refs_via_urlopen` fails with both libraries, because Python writes file URLs in another way there.

Functions, classes, arguments, results, warnings, errors and their messages, paths, order and causes match `jsonschema`
4.26.0.

## Known differences

- **Version.** `__version__` is the version of the original, `4.26.0`, because programs ask for it.
  `__oxiport_version__` is the version of the port.
- **Tests.** The folders `tests` and `benchmarks` of the original are not in the installed package.
- **Command.** The command is called `oxiport-jsonschema`, so that both libraries can be installed together.
- **Other packages.** They import `jsonschema`, which is the original. The README shows how to let that name stand for the
  port.
- **Monkeypatching.** The library notices when a program replaces something in its modules and classes that matters for
  the result, and then does what the original does. It does not notice other values for methods inside the library
  `referencing`, or changes of the standard library other than `re.compile` and `re.search`. When references are used
  for the first time, a check compares Rust with the installed version of `referencing`, and Python follows all
  references if they do not agree.
- **Changes from another thread.** While Rust checks data, no other thread changes it, and a program that changes a schema
  or data from a second thread can see another moment of the change than with the original.
- **Tracing.** Debuggers and profilers do not see calls of Python functions for the parts that Rust checks.

`tests/test_differential.py` compares random schemas, data, references and changed classes with the original.

## Slower paths

These give the same results using the original Python code for a part of the work or all of it:

- making errors: Python looks again at each keyword that is not valid, and Rust at the keywords below it
- keywords, type checks and format checks of your own
- a schema for which most of the data is wrong: after a few times, Rust looks at it only now and then
- the deprecated `RefResolver`, and references that load a schema from the internet or a file
- values that are not exactly `dict`, `list`, `str`, `int`, `float`, `bool` or `None`, such as `OrderedDict`, tuples and
  `Decimal`, and property names that are not `str`
- schemas with mistakes that make the original raise an error, such as an unknown type, a wrong pattern or a reference to
  nothing
- more than 100 schemas inside each other for one value, and calls near the limit for recursion

If a program uses several interpreters, everything runs in the original Python code in all but the first one. `rpds-py`,
which both libraries need, does not work in several interpreters with some versions of Python.
