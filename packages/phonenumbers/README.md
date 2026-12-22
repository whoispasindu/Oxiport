# oxiport-phonenumbers

A drop-in replacement for [phonenumbers](https://github.com/daviddrysdale/python-phonenumbers), the Python version of
Google's libphonenumber, with its core written in Rust. It has the same functions, classes, arguments, error messages
and results.

The [website](https://oxiport.whoispasindu.workers.dev/tools/phonenumbers/) shows every benchmark and the main
differences.

```sh
pip install oxiport-phonenumbers
```

```diff
-import phonenumbers
+import oxiport_phonenumbers as phonenumbers
-from phonenumbers import geocoder
+from oxiport_phonenumbers import geocoder
```

```python
number = phonenumbers.parse("020 8366 1177", "GB")
phonenumbers.is_valid_number(number)
phonenumbers.format_number(number, phonenumbers.PhoneNumberFormat.INTERNATIONAL)
geocoder.description_for_number(number, "en")
```

## Speed

| Operation | phonenumbers | oxiport | Speedup |
| --- | ---: | ---: | ---: |
| Parse an international number | 0.0099 ms | 0.00105 ms | 9.4x |
| Parse a national number | 0.0116 ms | 0.00123 ms | 9.4x |
| Check whether a number is valid | 0.0071 ms | 0.00045 ms | 15x |
| Check whether a number is possible | 0.00071 ms | 0.00024 ms | 2.9x |
| Find the type of a number | 0.0068 ms | 0.00045 ms | 15x |
| Format as E164 | 0.00028 ms | 0.00027 ms | 1x |
| Format as international | 0.00325 ms | 0.00099 ms | 3.2x |
| Format as national | 0.00395 ms | 0.00108 ms | 3.6x |
| Compare two numbers written differently | 0.0253 ms | 0.00179 ms | 14x |
| Find 200 numbers in a text | 7.13 ms | 1.36 ms | 5.2x |
| Search 8,400 characters without numbers | 4.69 ms | 0.435 ms | 10x |
| Format while typing 10 digits (Python code) | 0.0505 ms | 0.0488 ms | 1x |
| Find the place of a number | 0.0113 ms | 0.00152 ms | 7.4x |
| Find the carrier of a number | 0.0114 ms | 0.00148 ms | 7.7x |
| Find the time zone of a number | 0.0079 ms | 0.00121 ms | 6.5x |
| Start Python and import the library | 118 ms | 111 ms | 1x |
| Start Python and import the geocoder | 2616 ms | 118 ms | 22x |
| Start Python and import the carrier names | 314 ms | 114 ms | 2.7x |

Measured on an Intel Core i5-13420H, Windows 11, CPython 3.12.15, phonenumbers 9.0.46, on Dec 22, 2026. Run
`pytest bench` to measure it yourself. Both libraries ran on the same processor cores, and the table shows the lower of
two runs. Starting Python alone takes about 50 ms.

`AsYouTypeFormatter` still uses the original Python code, so it is not faster, and neither is the E164 style. Unusual input goes through the original
Python code at about its speed. COMPAT.md lists those cases.

## Compatibility

All 329 upstream tests of phonenumbers 9.0.46 also pass here, unmodified. Random numbers and texts are also compared
with the original on every change, and so are programs that change the library's data or replace its functions.
[COMPAT.md](https://github.com/whoispasindu/Oxiport/blob/main/packages/phonenumbers/COMPAT.md) lists the few known
differences.

The phone number data is that of phonenumbers 9.0.46. Countries change their numbers often, so update when a new version
comes out.

Wheels support CPython 3.9 and newer.

## Credits and license

The API, the phone number data and the Python code come from
[phonenumbers](https://github.com/daviddrysdale/python-phonenumbers) by David Drysdale and contributors, a port of
Google's [libphonenumber](https://github.com/google/libphonenumber).

Released under the Apache-2.0 license, the same as the original. The notices of the Rust crates inside the compiled
files are in `THIRD-PARTY-LICENSES.txt`.
