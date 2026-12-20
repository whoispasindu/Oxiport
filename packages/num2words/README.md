# oxiport-num2words

A drop-in replacement for [num2words](https://github.com/savoirfairelinux/num2words) with its core written in Rust. It
has the same functions, arguments and results. Rust writes whole numbers in all 56 languages. Numbers in the millions
are written about 80 times faster in Finnish, 50 times faster in French and 20 times faster in English.

The [website](https://oxiport.whoispasindu.workers.dev/tools/num2words/) shows every benchmark and the main differences.

```sh
pip install oxiport-num2words
```

```diff
-from num2words import num2words
+from oxiport_num2words import num2words
```

```python
num2words(42)  # 'forty-two'
num2words(42, to="ordinal")  # 'forty-second'
num2words(1234.56, to="currency", lang="fr")
```

If your code uses `import num2words`, write `import oxiport_num2words as num2words`.

## Speed

| Operation | num2words | oxiport | Speedup |
| --- | ---: | ---: | ---: |
| 1,234,567 in Finnish | 0.0939 ms | 0.00118 ms | 79x |
| 1,234,567 in French | 0.152 ms | 0.00276 ms | 54x |
| 1,234,567 in German | 0.15 ms | 0.00296 ms | 50x |
| 1,234,567 in English | 0.0548 ms | 0.00252 ms | 21x |
| 1,234,567 in Japanese | 0.019 ms | 0.000926 ms | 20x |
| 1,234,567 as an English ordinal | 0.0556 ms | 0.00326 ms | 17x |
| 1,234,567 in Arabic | 0.0106 ms | 0.00129 ms | 8.2x |
| 1,234.56 as English currency | 0.0412 ms | 0.00536 ms | 7.7x |
| 3.14 in English | 0.0194 ms | 0.00267 ms | 7.3x |
| 1,234,567 in Russian | 0.00859 ms | 0.00123 ms | 7x |
| 1,234,567 in Spanish | 0.016 ms | 0.0026 ms | 6.2x |
| 1987 as an English year | 0.0164 ms | 0.00304 ms | 5.4x |
| 1,234,567 in Italian | 0.00475 ms | 0.00105 ms | 4.5x |
| 1,234,567 in Polish | 0.00377 ms | 0.000898 ms | 4.2x |
| 7 in English | 0.00559 ms | 0.00158 ms | 3.5x |
| 1,234,567 in Turkish | 0.00365 ms | 0.00116 ms | 3.2x |
| 1,234,567 in Portuguese | 0.0209 ms | 0.00815 ms | 2.6x |
| Start Python and write one number | 98.8 ms | 72.1 ms | 1.4x |
| 10^45 in English | 0.00487 ms | 0.00573 ms | 0.85x |
| 3.14 in Japanese | 0.00727 ms | 0.011 ms | 0.66x |
| 3.14 in Hungarian | 0.00127 ms | 0.00249 ms | 0.51x |

Measured on an Intel Core i5-13420H, Windows 11, CPython 3.12.15, num2words 0.5.14, on Dec 20, 2026. Run `pytest bench`
to measure it yourself. Starting Python alone takes about 44 ms. Importing is faster because each language is loaded
when you first use it.

### Which languages are faster

Whole numbers are faster in every language. How much depends on the original, which is slow in some languages and quick
in others.

29 languages use one shared Rust engine, which also writes decimals except in Portuguese and Tajik: Catalan, Danish,
Dutch, English (also India and Nigeria), Esperanto, French (also Algeria, Belgium and Switzerland), German, Icelandic,
Kannada, Korean, Norwegian, Portuguese (also Brazil), Romanian, Slovenian, Spanish (also Colombia, Costa Rica,
Guatemala, Nicaragua and Venezuela), Swedish, Tajik and Telugu.

In the other 27 languages, Rust writes the whole numbers and the original Python code does the rest: Amharic, Arabic,
Azerbaijani, Belarusian, Bengali, Chechen, Czech, Finnish, Hebrew, Hungarian, Indonesian, Italian, Japanese, Kazakh,
Latvian, Lithuanian, Persian, Polish, Russian, Serbian, Slovak, Tetum, Thai, Turkish, Ukrainian, Vietnamese and Welsh.
Numbers in the millions are about 2 to 20 times faster there, and 80 times in Finnish. Decimals, ordinals and prices
gain less, and some take up to 4 microseconds longer than in the original.

## Compatibility

All 1,434 tests of num2words 0.5.14 pass unmodified. Random numbers in 55 languages are also compared with the original
on every change. [COMPAT.md](https://github.com/whoispasindu/Oxiport/blob/main/packages/num2words/COMPAT.md) lists the
known differences.

Wheels support CPython 3.9 and newer.

## Command line

```sh
pip install "oxiport-num2words[cli]"
oxiport-num2words 24120.10
```

## Credits and license

The API, the language rules and the Python code come from
[num2words](https://github.com/savoirfairelinux/num2words) by Taro Ogawa, Savoir-faire Linux and its contributors.
LGPL-2.1-or-later, the same as the original. The license is in `COPYING`, and the notices of the Rust crates inside the
compiled files are in `THIRD-PARTY-LICENSES.txt`.
