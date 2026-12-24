# Compatibility with jsbeautifier 2.0.3

The upstream tests of `jsbeautifier` 2.0.3 pass here, unmodified, apart from the two tests of the MyObfuscate unpacker:
the source release lacks the two sample files that they read, so they cannot run with the original either.
`tests/upstream/conftest.py` points `import jsbeautifier` at the port.

Output, options, signatures, exceptions and messages match `jsbeautifier` 2.0.3, including its bugs. For example, a
`templating` list with `smarty` raises `AttributeError`, as in the original.

## Known differences

- **Version.** `__version__` is the version of the original, `2.0.3`. `__oxiport_version__` is the version of the port.
- **Command.** The command is called `oxiport-js-beautify`, so that both libraries can be installed together. Its
  usage text is that of the original.
- **Tracing and monkeypatching.** The library notices when a program replaces something in its classes and modules, and
  then does what the original does. It does not notice changes to the standard library, such as another `re.compile`, or
  a changed `__code__` of a function. Tracebacks show other frames.
- **Time of Ctrl+C.** Ctrl+C is looked at now and then, so it can take a moment.

## Slower paths

These give the same results using the original Python code:

- a `Beautifier` object that you call yourself, and `Tokenizer`, `Output` and the other classes used on their own
- a source that is not a plain `str`
- anything replaced or changed in the classes and modules of the beautifier
- `indent_size` below 0 or over 64, `indent_level` over 200, and numbers that do not fit in 64 bits
- text with half of a surrogate pair, also one that `unescape_strings` would make
- input for which the original raises an error
- template strings nested more than 50 deep, results over 256 MB, and calls close to Python's recursion limit
- all interpreters but the first that uses the library, in programs with subinterpreters

The unpackers, which look at each source first, are the original Python code in all cases.
