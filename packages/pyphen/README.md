# oxiport-pyphen

A drop-in replacement for [Pyphen](https://github.com/Kozea/Pyphen) with its core written in Rust. It has the same
functions, arguments and results, and the same 51 dictionaries. Dictionaries load about 20 times faster and new words
are hyphenated about 7 times faster.

The [website](https://oxiport.whoispasindu.workers.dev/tools/pyphen/) shows every benchmark and the main differences.

```sh
pip install oxiport-pyphen
```

```diff
-import pyphen
+import oxiport_pyphen as pyphen
```

```python
dic = pyphen.Pyphen(lang="en_US")
dic.inserted("hyphenation")  # 'hy-phen-ation'
dic.wrap("hyphenation", 8)  # ('hyphen-', 'ation')
```

## Speed

| Operation | Pyphen | oxiport | Speedup |
| --- | ---: | ---: | ---: |
| Load the German dictionary | 380 ms | 16.9 ms | 22x |
| Load the Hungarian dictionary | 371 ms | 21.3 ms | 17x |
| Load the English dictionary | 37.9 ms | 2.1 ms | 18x |
| Load the French dictionary | 8.96 ms | 0.411 ms | 21x |
| Hyphenate 55 new German words | 0.829 ms | 0.0978 ms | 8.5x |
| Hyphenate 71 new English words | 0.757 ms | 0.109 ms | 6.9x |
| Start Python and hyphenate one word in German | 551 ms | 112 ms | 4.9x |
| Start Python and hyphenate one word in English | 198 ms | 105 ms | 1.9x |
| Hyphenate 71 repeated words | 0.0426 ms | 0.0415 ms | 1.03x |
| Wrap 71 repeated words | 0.0557 ms | 0.0558 ms | 1x |

Measured on an Intel Core i5-13420H, Windows 11, CPython 3.12.15, Pyphen 0.19.0, on Dec 20, 2026. Run `pytest bench`
to measure it yourself. Both libraries ran on the same processor cores. Starting Python alone takes about 46 ms.

Both libraries remember each word after its first use, so repeated words are not faster.

## Compatibility

All 17 tests of Pyphen 0.19.0 pass unmodified. Every dictionary, random words and random dictionary files are also
compared with the original on every change.
[COMPAT.md](https://github.com/whoispasindu/Oxiport/blob/main/packages/pyphen/COMPAT.md) lists the known differences.

Wheels support CPython 3.9 and newer.

## Credits and license

The API, the dictionaries and the fallback code come from [Pyphen](https://github.com/Kozea/Pyphen) by CourtBouillon
and Kozea, based on python-hyphenator by Wilbert Berendsen. The dictionaries come from
[LibreOffice](https://git.libreoffice.org/dictionaries), and the `README_hyph_*` files next to them name their authors
and terms.

Released under the GPL 2.0+, LGPL 2.1+ or MPL 1.1, the same as the original. The notices of the Rust crates inside the
compiled files are in `THIRD-PARTY-LICENSES.txt`.
