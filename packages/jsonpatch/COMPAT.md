# Compatibility with jsonpatch 1.49

The upstream tests of `jsonpatch` 1.49 also pass here, unmodified. `tests/upstream/` is a copy of the tests in the 1.49
release, and `tests/conftest.py` points `import jsonpatch` and `import jsonpatch_cli` at the port. `ext_tests.py` needs
test files that are not in the release, so it does not run. One test needs POSIX file permissions and is skipped on
Windows.

Classes, functions, arguments, results and exceptions match `jsonpatch` 1.49.

## Known differences

- **Module name.** Classes belong to `oxiport_jsonpatch`, which tracebacks and pickles show.
- **Versions.** `__version__` is the version of the original, `1.49`. `__oxiport_version__` is the version of the port.
- **The commands.** They are `oxiport-jsonpatch` and `oxiport-jsondiff`.
- **Other packages.** Code that imports `jsonpatch` gets the original, unless `sys.modules["jsonpatch"]` is the port.
- **Monkeypatching.** The library notices when a program replaces or adds a name in the module, its classes,
  `JsonPointer`, `json` or `copy`, and then runs the original code. It does not notice a new `__code__` of a function or
  a function replaced in the module `builtins`.
- **Tracing.** Debuggers and profilers do not see the calls that Rust does.

## Slower paths

These give the same results using the original Python code:

- `atomic=True`
- subclasses of `JsonPatch` or `JsonPointer`, and patches with attributes of your own
- your own `dumps` or `loads`
- values that are not plain JSON data, such as tuples, `OrderedDict` and other subclasses, `bytes` and sets, and keys
  that are not `str`
- `NaN` and integers of more than 64 bits in `make_patch`, and text with lone surrogates
- documents nested deeper than 200 levels
- the operation that fails, and those after an operation that Rust does not know
- objects with a key that occurs twice in a patch given as JSON text
- `to_string` and the commands

Everything runs in the original Python code in all interpreters but the first that uses the library, in programs with
subinterpreters.
