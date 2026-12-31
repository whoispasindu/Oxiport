# Compatibility with html5lib 1.1

The tests in `tests/upstream` come from the html5lib 1.1 release. The test fixture directs their imports to the port.
`tests/test_testdata.py` runs the upstream tree-construction and tokenizer data files with the original test classes,
in place of the original's own pytest plugin. 993 of these 24,070 cases and two tests of `test_encoding.py` fail for
html5lib 1.1 too. They are listed in `tests/known_failures.txt`, and the port gives the same result for each of them.
Differential tests compare the port and the original on random and edge-case documents.

## Known differences

- Python classes belong to `oxiport_html5lib`. Pickles and tracebacks use that name.
- `__version__` stays `1.1`. `__oxiport_version__` reports `0.1.0`.
- Other packages that import `html5lib` directly still use the original package.
- Debuggers and profilers see the Python entry point `HTMLParser.mainLoop` for work that runs in Rust.
- The guard checks replaced bindings. In-place edits to a function's `__code__` keep its original binding.
- Internal `TreeBuilder` wrapper attributes (`document`, `openElements`, `activeFormattingElements`, `headPointer`,
  `formPointer`) are built on first access after a Rust parse, around the same finished ElementTree elements.

## Stays Python

The following parts stay in the original Python code:

- The `lxml` and `dom` tree builders, and custom tree builders or subclasses.
- All tree walkers, tree adapters, filters, and the serializer (`serialize` and `HTMLSerializer`).
- `HTMLParser(debug=True)`, subclasses of `HTMLParser` or `HTMLTokenizer`, and custom input streams.
- Documents parsed with `strict=True` when a parse error occurs (the original Python parser raises `ParseError`).
- Inputs containing lone surrogates, non-`str` stream chunks, or calls made after replacing watched functions, methods,
  constants, or `xml.etree.ElementTree.Element` / `Comment`.
- Subinterpreters other than the interpreter that loaded the Rust extension first.
