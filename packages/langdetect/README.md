# oxiport-langdetect

A drop-in replacement for [langdetect](https://github.com/Mimino666/langdetect) with its core written in Rust. It has the
same functions, classes, language profiles and, for the same seed, the same results.

The [website](https://oxiport.whoispasindu.workers.dev/tools/langdetect/) shows every benchmark and the main differences.

```sh
pip install oxiport-langdetect
```

```diff
-import langdetect
+import oxiport_langdetect as langdetect
```

```python
langdetect.DetectorFactory.seed = 0

langdetect.detect("War doesn't show who's right, just who's left.")
# 'en'

langdetect.detect_langs("Otec matka syn.")
# [pl:0.8571394483837576, fi:0.14285787958897214]
```

## Speed

| Operation | langdetect | oxiport | Speedup |
| --- | ---: | ---: | ---: |
| `detect`, long text | 23.4 ms | 0.466 ms | 50x |
| `detect`, uncertain text | 7.19 ms | 0.214 ms | 34x |
| `detect`, short text | 0.858 ms | 0.0359 ms | 24x |
| `detect_langs`, short text | 0.856 ms | 0.0358 ms | 24x |
| A detector with `append` and `detect` | 0.856 ms | 0.0357 ms | 24x |
| `detect`, medium text | 1.2 ms | 0.0535 ms | 22x |
| `detect_langs`, medium text | 1.19 ms | 0.0534 ms | 22x |
| `detect`, Arabic | 0.462 ms | 0.0271 ms | 17x |
| `detect`, Vietnamese | 0.275 ms | 0.0247 ms | 11x |
| `detect`, Japanese | 0.261 ms | 0.0261 ms | 10x |
| Load the 55 language profiles | 231 ms | 36.7 ms | 6.3x |
| `get_probabilities` a second time | 0.00173 ms | 0.00183 ms | 0.95x |
| Start Python and detect once | 377 ms | 144 ms | 2.6x |

Measured on an Intel Core i5-13420H, Windows 11, CPython 3.12.15, langdetect 1.0.9, on Dec 24, 2026. Run `pytest bench`
to measure it yourself. Both libraries ran on the same processor cores, and the table shows the lower of two runs. The
short text has 46 letters, the medium one 520 and the long one 10,500. The texts in other languages have 42 to 75.
Starting Python is part of the last row.

Very short calls gain the least: most of their time is the Python code around the Rust core. `get_probabilities` on a
detector that already has its result runs the original Python code.

## Compatibility

The upstream tests of langdetect 1.0.9 pass here, unmodified. Random texts, seeds and settings are also compared with the
original on every change.
[COMPAT.md](https://github.com/whoispasindu/Oxiport/blob/main/packages/langdetect/COMPAT.md) lists the known differences.

Wheels support CPython 3.9 and newer. The package has no dependencies.

## Credits and license

The API and the Python code come from [langdetect](https://github.com/Mimino666/langdetect) by Michal "Mimino" Danilak,
a port of Google's [language-detection](https://github.com/shuyo/language-detection) library by Nakatani Shuyo,
Cybozu Labs, Inc. The language profiles come from that library.

Released under the Apache License 2.0, the same as the original; see `LICENSE` and `NOTICE`. The notices of the Rust
crates inside the compiled files are in `THIRD-PARTY-LICENSES.txt`.
