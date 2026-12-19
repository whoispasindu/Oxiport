# Compatibility with num2words 0.5.14

1,434 of 1,434 upstream tests pass. `tests/upstream/` is an unmodified copy of the `tests/` folder at tag
[v0.5.14](https://github.com/savoirfairelinux/num2words/tree/v0.5.14/tests), plus a `conftest.py` that points
`import num2words` at the port.

## Known differences

- **Amharic.** For some numbers, such as 1,234,567, the original never returns. The port raises `NotImplementedError`.
- **Loading.** Languages are loaded when you first use them, not all at import. `CONVERTER_CLASSES` loads every language
  the first time you read it.
- **Command.** It is called `oxiport-num2words`, so both packages can be installed together. It needs the `cli` extra.
- **Version.** `__version__` describes the port. `__upstream_version__` is the version it matches.
- **Changing a language's tables in place.** The port notices changed `cards`, replaced attributes and replaced methods.
  After the first number, it misses changes inside the lists and dictionaries named `hundreds`, `modifiers` and
  `low_numwords`, and changes to the Romanian suffixes on the class. For the 27 languages that the
  [README](README.md#which-languages-are-faster) lists last, it also misses changes to the word lists in their modules,
  such as `lang_RU.THOUSANDS`, changes inside the word lists of a converter or class, and new word lists on an Arabic,
  Thai or Turkish converter. A subclass with its own words works.
- **Internal fields.** Turkish and Arabic converters keep notes about the last number in fields such as
  `integers_to_read`. They keep their old values when Rust writes the number.

## Kept from the original

These look like mistakes in the original. The port does the same:

- A Portuguese currency call that fails, for example with an unknown currency, shortens the minus word for later calls.
- Hungarian floats such as 10,000,000.0 raise `RecursionError`. The port raises it at once, without recursing.
- Arabic can change the precision of Python's `decimal` module for the whole thread.

## Slower paths

These give the same results using the original Python code, so they are not faster. The extra check costs up to about
4 microseconds. The slowest case we found is 3.14 in Hungarian, at about half the original's speed:

- decimals in Portuguese, Tajik and the 27 languages that the [README](README.md#which-languages-are-faster) lists last
- ordinals and prices in some of those 27 languages, such as Chechen
- Finnish in other cases than the nominative, and Japanese with `prefer`
- numbers of about 10^38 and above, and from 10^28 in Arabic and Bengali, and from 2^53 in Turkish
- floats of 2^53 and above
- subclasses that override how a number is split or joined, and converters with `is_title` set
