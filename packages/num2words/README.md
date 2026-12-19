# oxiport-num2words

A drop-in replacement for [num2words](https://github.com/savoirfairelinux/num2words) with its core written in Rust. It
has the same functions, arguments and results. Numbers in the millions are written about 50 times faster in French and
20 times faster in English.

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
| 1,234,567 in French | 0.148 ms | 0.00278 ms | 53x |
| 1,234,567 in German | 0.147 ms | 0.00302 ms | 48x |
| 1,234,567 in English | 0.0556 ms | 0.00258 ms | 21x |
| 1,234,567 as an English ordinal | 0.0556 ms | 0.00331 ms | 16x |
| 1,234.56 as English currency | 0.041 ms | 0.0053 ms | 7.7x |
| 3.14 in English | 0.0196 ms | 0.00265 ms | 7.4x |
| 1,234,567 in Spanish | 0.016 ms | 0.00262 ms | 6.1x |
| 1987 as an English year | 0.0166 ms | 0.00302 ms | 5.5x |
| 7 in English | 0.00569 ms | 0.00157 ms | 3.6x |
| 1,234,567 in Portuguese | 0.0209 ms | 0.011 ms | 1.9x |
| Start Python and write one number | 118 ms | 73 ms | 1.6x |
| 1,234,567 in Russian | 0.0091 ms | 0.00866 ms | 1.05x |
| 1,234,567 in Italian | 0.00486 ms | 0.00485 ms | 1x |
| 1,234,567 in Japanese | 0.019 ms | 0.0196 ms | 0.97x |
| 10^45 in English | 0.00506 ms | 0.00586 ms | 0.86x |

Measured on an Intel Core i5-13420H, Windows 11, CPython 3.12.15, num2words 0.5.14, on Dec 19, 2026. Run `pytest bench`
to measure it yourself. Starting Python alone takes about 44 ms. Importing is faster because each language is loaded
when you first use it.

### Which languages are faster

29 of the 56 languages use the Rust engine: Catalan, Danish, Dutch, English (also India and Nigeria), Esperanto, French
(also Algeria, Belgium and Switzerland), German, Icelandic, Kannada, Korean, Norwegian, Portuguese (also Brazil),
Romanian, Slovenian, Spanish (also Colombia, Costa Rica, Guatemala, Nicaragua and Venezuela), Swedish, Tajik and Telugu.

The other 27 languages run the original Python code at its original speed.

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
