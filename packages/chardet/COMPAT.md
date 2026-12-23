# Compatibility with chardet 7.7.0

12,024 upstream tests of `chardet` 7.7.0 pass here, unmodified, and the 12 that upstream marks as known failures fail here
too. `tests/upstream/` has unmodified copies of the tests in the 7.7.0 release. `tests/conftest.py` points
`import chardet` and `python -m chardet` at the port. Functions, arguments, results, confidence values, warnings and error
messages match `chardet` 7.7.0.

Four test files are left out. `test_benchmark.py` has speed limits that compare fast and slow parts of the original, and
`test_kernel_pxd.py`, `test_substitutions.py` and `test_utils.py` check scripts and build files that are not part of the
package. The sample files have no license, so they are not in this repository. CI downloads them from
[chardet/test-data](https://github.com/chardet/test-data). Without them, the tests that need them are skipped.

## Known differences

- **Version.** `__version__` is the version of the original. `__oxiport_version__` is the version of the port.
- **Command.** The command is called `oxiport-chardetect`, so that both packages can be installed.
- **Very repetitive text.** The compiled files of the original calculate with 32-bit numbers, which are too small when
  the same two bytes come back very often. The language of a long text can then be wrong: Thai text in UTF-16 is
  sometimes called Chinese. The original's Python code does not have this problem, and the port gives the same answer as
  that code.
- **Last digit on ARM.** On Linux with an ARM processor, the original's compiled files round the confidence of UTF-8 text
  slightly differently. The port does the same, but not while a program has a part of the library replaced.
- **Place of warnings.** Warnings about an excluded `no_match_encoding` or `empty_input_encoding` name the line that called
  the library, as with the original's Python code. Its compiled files name `sys`, line 1.
- **Monkeypatching.** The library notices when a program replaces functions, classes or tables in its modules, and then
  does what the original does. It does not notice changes inside of private tables, such as
  `pipeline.magic._RIFF_SUBTYPES[b"ABCD"] = "x"`, or changes that go around normal assignment.

`tests/test_differential.py` compares random text, bytes and options with the original.

## Slower paths

These give the same results using the original Python code, which is not compiled here. That makes them slower than with
the original's compiled files:

- everything, while a program has a part of the library replaced
- all interpreters but the first that uses the library, in programs with subinterpreters such as `mod_wsgi`
- calling the parts of `chardet.pipeline` and `chardet.models` directly, except `run_pipeline`
