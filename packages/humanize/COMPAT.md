# Compatibility with humanize 4.17.0

All 891 upstream tests of `humanize` 4.17.0 that test the library also pass here, unmodified. `tests/upstream/` is an
unmodified copy of the tests in the 4.17.0 release. `tests/conftest.py` points `import humanize` at the port, and skips the
two cases of `test_update_translations`: they test a script that only humanize's own repository has. Functions, arguments,
results, exceptions, error messages and translations match `humanize` 4.17.0.

## Known differences

- **Version.** `__version__` is the original's version, `4.17.0`. `__oxiport_version__` is the version of the port.
- **Monkeypatching.** The library notices when a program replaces something in its modules, and then does what the
  original does. It does not notice changes that go around normal assignment, such as `vars(module)["name"] = value`, or
  changes to Python itself, such as another `round` in `builtins` or other methods in the classes of `gettext`.
- **Clock.** `naturaldate` asks for today's date once. The original asks twice, so at midnight it can mix up two days.

`tests/test_differential.py` compares random numbers, dates, time spans and options with the original in every language.

## Slower paths

These give the same results using the original Python code, so they run at about the original's speed:

- `clamp` and `natural_list`, and `strftime`, which takes most of the time of `naturalday` and `naturaldate`
- numbers that are not plain `int`, `float` or `str`, such as `Decimal`, `Fraction`, `bool` and the types of `numpy`
- whole numbers from 2^63 on, `nan` and infinity, and text with anything but digits, a minus sign, a point and the
  separators of the language
- formats other than `%d`, `%i` and `%.1f` with any number of decimals up to 22
- values within a trillionth of a power of 1000, 1024 or 10, where the result depends on how the computer rounds
  logarithms; the exact powers are fast
- subclasses of `datetime`, `date` and `timedelta`, time spans of more than 600,000 days in `naturaltime` and
  `precisedelta`, and all dates while a test tool such as `freezegun` has stopped the clock
- translation objects other than plain `gettext.GNUTranslations`, and those with a fallback

Everything runs in the original Python code while a program has something in the library replaced, and in all interpreters
but the first that uses the library, in programs with subinterpreters such as `mod_wsgi`.
