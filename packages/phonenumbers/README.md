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
| Parse an international number | 0.0102 ms | 0.00101 ms | 10x |
| Parse a national number | 0.0117 ms | 0.00119 ms | 9.8x |
| Check whether a number is valid | 0.0071 ms | 0.00048 ms | 14x |
| Check whether a number is possible | 0.00071 ms | 0.00027 ms | 2.6x |
| Find the type of a number | 0.0067 ms | 0.00048 ms | 13x |
| Format as E164 | 0.00028 ms | 0.00021 ms | 1.3x |
| Format as international | 0.00325 ms | 0.00092 ms | 3.5x |
| Format as national | 0.00385 ms | 0.001 ms | 3.8x |
| Compare two numbers written differently | 0.0254 ms | 0.00169 ms | 15x |
| Find 200 numbers in a text | 7.12 ms | 1.23 ms | 5.7x |
| Search 8,400 characters without numbers | 4.73 ms | 0.423 ms | 11x |
| Format while typing 10 digits (Python code) | 0.0495 ms | 0.0481 ms | 1x |
| Find the place of a number | 0.0113 ms | 0.00154 ms | 7.3x |
| Find the carrier of a number | 0.0115 ms | 0.0015 ms | 7.6x |
| Find the time zone of a number | 0.0079 ms | 0.00126 ms | 6.2x |
| Start Python and import the library | 120 ms | 105 ms | 1.1x |
| Start Python and import the geocoder | 2574 ms | 109 ms | 23x |
| Start Python and import the carrier names | 302 ms | 108 ms | 2.7x |

Measured on an Intel Core i5-13420H, Windows 11, CPython 3.12.15, phonenumbers 9.0.46, on Dec 22, 2026. Run
`pytest bench` to measure it yourself. Both libraries ran on the same processor cores, and the table shows the lower of
two runs. Starting Python alone takes about 50 ms.

`AsYouTypeFormatter` still uses the original Python code, so it is not faster. Unusual input goes through the original
Python code at about its speed. COMPAT.md lists those cases.

## Compatibility

All 329 upstream tests of phonenumbers 9.0.46 also pass here, unmodified. Random numbers and texts are also compared
with the original on every change.
[COMPAT.md](https://github.com/whoispasindu/Oxiport/blob/main/packages/phonenumbers/COMPAT.md) lists the known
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
