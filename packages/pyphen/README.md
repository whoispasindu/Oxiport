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
| Load the German dictionary | 356 ms | 15.1 ms | 24x |
| Load the Hungarian dictionary | 343 ms | 19.4 ms | 18x |
| Load the English dictionary | 34.1 ms | 1.82 ms | 19x |
| Load the French dictionary | 8.1 ms | 0.434 ms | 19x |
| Hyphenate 55 new German words | 0.811 ms | 0.109 ms | 7.4x |
| Hyphenate 71 new English words | 0.745 ms | 0.121 ms | 6.2x |
| Start Python and hyphenate one word in German | 483 ms | 109 ms | 4.4x |
| Start Python and hyphenate one word in English | 156 ms | 110 ms | 1.4x |
| Hyphenate 71 repeated words | 0.0423 ms | 0.0459 ms | 0.92x |
| Wrap 71 repeated words | 0.0551 ms | 0.0586 ms | 0.94x |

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
