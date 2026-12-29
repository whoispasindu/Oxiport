# Compatibility with sacrebleu 2.6.0

139 of 139 upstream tests pass. `tests/upstream` holds the tests of the sacrebleu 2.6.0 release, and `tests/conftest.py`
points their imports at the port. The sample file of `test_significance.py` is not in this repository.
`python scripts/samples.py sacrebleu` downloads it, and CI does the same. Six of the tests download test sets and are
skipped unless `SACREBLEU_DOWNLOADS` is set. `test_dataset.py` downloads every test set and is not run.

Differential tests compare the two libraries on random and edge-case inputs.

## Known differences

- Python classes belong to `oxiport_sacrebleu`. Pickles and tracebacks use that package name.
- `__version__` reports `2.6.0`. `__oxiport_version__` reports `0.1.0`.
- The command is named `oxiport-sacrebleu`. Other packages that import `sacrebleu` still get the original library.
- `metric._ref_cache` is a lazy `References` sequence until Python code inspects it. Looking inside (`len`, indexing,
  iteration, equality, `repr`, copying, or pickling) builds the original list of dictionaries once. Pickling it gives a
  plain `list`.
- Debuggers and profilers see the Python entry points for work that runs in Rust.
- The guards check replaced bindings on modules and classes. An in-place edit to a function's `__code__` keeps its
  original binding.

## Python paths

- Tokenizers other than `13a`, `re`, `char`, `none`, and Western `TercomTokenizer` (such as `intl`, `zh`, `ja-mecab`,
  `ko-mecab`, `spm`, `flores101`, `flores200`, `spBLEU-1K`, custom tokenizers, and TER with `asian_support=True`) call
  Python's `_preprocess_segment`, while Rust still counts n-grams and computes TER edit distance.
- Non-ASCII lowercasing uses Python's `str.lower` so Unicode case rules match the running Python version.
- Subclasses, non-exact container or string types, `bool` passed where an `int` is expected, lone surrogates, empty or
  all-`None` reference segments, out-of-range orders or `beta`, materialized or option-mismatched reference caches,
  shadowed instance methods, and replaced module or class bindings use the original Python code.
- Errors (such as missing references or TER beam failures) are raised by the original Python code with the same type
  and message.
- Scores, signatures, `compute_bleu`, significance tests, datasets, and the command line run the original Python code.
- In programs with subinterpreters, the Rust extension runs in its home interpreter. Other interpreters use Python.
