# oxiport-dateparser

A drop-in replacement for [dateparser](https://github.com/scrapinghub/dateparser) with its language detection,
translation, and date reading written in Rust. It keeps the `dateparser` 1.5.1 API, languages, settings, and results.

The [website](https://oxiport.whoispasindu.workers.dev/tools/dateparser/) shows every benchmark and the main
differences.

```sh
pip install oxiport-dateparser
```

```diff
-import dateparser
+import oxiport_dateparser as dateparser
```

```python
import oxiport_dateparser as dateparser
from oxiport_dateparser.search import search_dates

dateparser.parse("Friday, 5 March 2021 at 10:35 PM")
dateparser.parse("il y a 2 semaines")
dateparser.parse("5 марта 2021 г.", languages=["ru"])
dateparser.parse("tomorrow", settings={"TIMEZONE": "Asia/Colombo"})

search_dates("The first launch was on 4 October 1957.", languages=["en"])
```

The command line tool is installed as `oxiport-dateparser-download`.

## What runs in Rust

- Cleaning the text, finding which of the 205 languages it fits, and translating it to English words.
- Reading absolute dates, relative dates ("3 days ago"), quarters, short Roman years, parts of the day, and time zones.
- Applying the settings for date order, preferred dates, required parts, and strict parsing.

## What uses the original Python code

Everything else is the original `dateparser` 1.5.1 Python code, including `date_formats`, `search_dates` (its search
runs in Python and translates in Rust), fractional amounts such as "1.5 hours ago", other calendars, language detection
functions, and rarely used settings.

## Speed

| Operation | dateparser | oxiport | Speedup |
| --- | ---: | ---: | ---: |
| “June 15, 2024”, any language | 0.69 ms | 0.0185 ms | 37x |
| “15 June 2024 14:30:00 EST” | 1.7 ms | 0.0439 ms | 38x |
| “2024年6月15日”, any language | 0.975 ms | 0.0398 ms | 24x |
| “Wednesday, June 15, 2024 at 3:45:30 PM” | 0.997 ms | 0.0412 ms | 24x |
| “2024-06-15” | 0.626 ms | 0.0277 ms | 22x |
| “15 juin 2024 14:30” | 0.649 ms | 0.0295 ms | 21x |
| “15 июня 2024 14:30” | 0.745 ms | 0.0374 ms | 19x |
| “3 days ago” | 0.324 ms | 0.0244 ms | 13x |
| Text that is not a date, any language | 7.85 ms | 0.731 ms | 10x |
| Find four dates in a paragraph | 5.8 ms | 1.12 ms | 5.1x |
| “1.5 hours ago” | 0.361 ms | 0.19 ms | 1.9x |
| “15/06/2024” with date_formats | 0.0185 ms | 0.0191 ms | 1x |
| Start Python and import the library | 249 ms | 257 ms | 1x |

Median times on an Intel Core i5-13420H with Windows 11 and CPython 3.12, the lower of two runs. Run `pytest bench` to
measure it on your machine. Unless marked "any language", the language is given.

The first call without a language loads the data of up to 205 languages. For text that is not a date it takes about 0.7
seconds instead of 2.2. Text with the Turkish letter `İ` falls back to Python after Rust has looked at it, which makes
it about 10% slower than the original.

## Compatibility

[COMPAT.md](COMPAT.md) lists the known differences and the paths that fall back to Python.

The package supports Python 3.10 and newer.

## Credits and license

The API, the language data, and the Python code come from [dateparser](https://github.com/scrapinghub/dateparser) by
Scrapinghub and the `dateparser` contributors.

Released under the BSD-3-Clause license, the same as the original. The notices of the Rust crates inside the compiled
files are in `THIRD-PARTY-LICENSES.txt`.
