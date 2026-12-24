# Compatibility with jmespath 1.1.0

The upstream tests of `jmespath` 1.1.0 pass here, unmodified. `tests/upstream/tests/` is a copy of the tests at the
1.1.0 tag of the original's repository (the release on PyPI has the test files without their data), and
`tests/upstream/conftest.py` points `import jmespath` at the port.

Functions, classes, arguments, results, parsed dictionaries, warnings and exceptions match `jmespath` 1.1.0.

## Known differences

- **Version.** `__version__` is the version of the original, `1.1.0`. `__oxiport_version__` is the version of the port.
- **Command.** The original installs `jp.py`. Here the command is `oxiport-jp`, or `python -m oxiport_jmespath.jp`.
- **Module names.** Where the text of an object names its module, it says `oxiport_jmespath`. An example is
  `to_string(&a)`, which gives the text of an internal object.
- **Private attributes of a parser.** For expressions of 32 characters or more, `Parser.tokenizer` and
  `Parser._tokens` are not filled in.
- **Recursion.** Rust code does not count towards `sys.getrecursionlimit()`. A call made very close to the limit can
  succeed where the original raises `RecursionError`.
- **Comparing odd keys.** If a dictionary has keys that are not text, with an `__eq__` of your own and the hash of a
  field's name, a long loop that Rust has to give up can call that `__eq__` twice. The results are the same.
- **Monkeypatching.** The library notices when a program replaces something in its modules and classes or changes a
  list or dictionary in them, and then runs the original's Python code. It does not notice changes to the standard
  library, such as another `json.loads` method or `builtins.sum`.

## Where Python does the work

These give the same results through the original's Python code:

- expressions below 32 characters are parsed in Python;
- picking fields, comparing and building one object are done in Python, because they are faster there. Rust takes over
  loops over 24 or more elements, `flatten` over 64 or more, `sort_by` and the like over 24 or more, and functions such
  as `sum` and `sort` over 200 or more;
- errors and warnings: Rust gives up and Python raises or warns;
- data that is not made of `dict`, `list`, `str`, `int`, `float`, `bool`, `None` and `OrderedDict`, as soon as an
  expression looks into it (passing such a value through is no problem);
- your own `custom_functions` when a loop calls a function, other `dict_cls` types, subclasses of `TreeInterpreter`
  and `Parser`, and other interpreters than the first.

`tests/test_differential.py` compares random expressions and data with the original.
