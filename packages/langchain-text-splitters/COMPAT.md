# Compatibility with langchain-text-splitters 1.2.0

The upstream unit tests of `langchain-text-splitters` 1.2.0 also pass here, unmodified. `tests/upstream/` is a copy of
the tests in the 1.2.0 release, and `tests/conftest.py` points `import langchain_text_splitters` at the port. The
integration tests are left out, because they download language models.

Classes, methods, arguments, results, warnings and exceptions match `langchain-text-splitters` 1.2.0.

## Known differences

- **Module name.** Classes belong to `oxiport_langchain_text_splitters`, which tracebacks and pickles show. Warnings go
  to the same loggers as in the original, such as `langchain_text_splitters.base`.
- **Version.** `__oxiport_version__` is the version of the port. Like the original, the package has no `__version__`.
- **Tokenizers.** Pieces of up to 16 bytes that occur again in the same call are given to the tokenizer once.
- **Warnings.** Those about chunks that are too long are logged at the end of the merge, in the same order, and their
  records name another function and line.
- **Monkeypatching.** The library notices when a program replaces or adds a name in its modules, its classes, `re`,
  `json` or `copy`, and then runs the original code. It does not notice a new `__code__` of a function or a function
  replaced in the module `builtins`.
- **Tracing.** Debuggers and profilers do not see the calls that Rust does.

## Slower paths

These give the same results using the original Python code:

- length functions other than `len` and those of the two tokenizer methods
- a `chunk_size` or `chunk_overlap` that is not an `int`, and options of unusual types
- `custom_header_patterns`
- subclasses with methods of their own, and splitters with methods replaced on the object
- subclasses of `str`, and text with lone surrogates
- JSON data with other types than `dict`, `list`, `str`, `int`, `float`, `bool` and `None`, or with keys that are not
  `str`
- data nested deeper than 200 levels, and more than 200 separators used one inside the other
- the HTML splitters, `TokenTextSplitter`, and the splitters built on NLTK, spaCy, KoNLPy and Sentence Transformers

Everything runs in the original Python code in all interpreters but the first that uses the library, in programs with
subinterpreters.
