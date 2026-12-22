# Compatibility with phonenumbers 9.0.46

All 329 upstream tests of `phonenumbers` 9.0.46 also pass here, unmodified. `tests/upstream/` is an unmodified copy of
the `tests/` folder of the 9.0.46 release with its two scripts that run the tests. `tests/conftest.py` points
`import phonenumbers` at the port. Public functions, classes, signatures, exceptions, error messages, metadata and
results match `phonenumbers` 9.0.46.

## Known differences

- **Version.** `__version__` describes the port. `__upstream_version__` is `"9.0.46"`, the version it matches.
- **Compiled functions.** Functions such as `parse`, `format_number` and `is_valid_number` are compiled. They cannot
  become methods by assigning them to a class, take no new attributes, `inspect.getsource` does not work on them, and
  `help()` shows a shorter text.
- **Changed metadata.** Registering other metadata, replacing or adding to `COUNTRY_CODE_TO_REGION_CODE` and
  `SUPPORTED_REGIONS`, and changing or replacing `GEOCODE_DATA`, `LOCALE_DATA`, `CARRIER_DATA` and `TIMEZONE_DATA` in the
  `geocoder`, `carrier` and `timezone` modules work as before. Changes inside a `PhoneMetadata` object that was used
  before, such as another format in its `number_format`, or another value for a country code that is already in
  `COUNTRY_CODE_TO_REGION_CODE`, are only noticed after a call of `phonenumberutil._regenerate_derived_data()`.
- **Monkeypatching.** Replacing internal functions and constants, such as `phonenumberutil._parse_helper` or
  `PhoneNumberMatcher._extract_match`, is not noticed by the compiled functions. Subclasses of `PhoneNumberMatcher` use
  the original Python code.
- **Data files.** The descriptions of places, carriers and time zones are packed into the compiled file. The modules
  `geodata.data0` to `geodata.data26` and their like in `carrierdata` and `tzdata` do not exist. `GEOCODE_DATA` and the other
  dictionaries are built when a program first reads them.

## Slower paths

These give the same results using the original Python code, so they run at about the original's speed:

- `AsYouTypeFormatter`, `format_by_pattern`, and the parts of the rarer formatting functions around their calls to
  `format_number`, `number_type` and the like
- `parse` with `numobj`, and text with lone surrogates or of a subclass of `str`
- numbers whose fields have unusual values, such as a missing country code or a national number over 2^64
- formatting a number whose national number is 0
