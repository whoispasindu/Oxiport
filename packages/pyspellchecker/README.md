# oxiport-pyspellchecker

A drop-in replacement for [pyspellchecker](https://github.com/barrust/pyspellchecker) with its core written in Rust.
It has the same classes, arguments and results, and corrects badly misspelled words about 100 times faster.

The [website](https://oxiport.whoispasindu.workers.dev/tools/pyspellchecker/) shows every benchmark and the main differences.

```sh
pip install oxiport-pyspellchecker
```

```diff
-from spellchecker import SpellChecker
+from oxiport_pyspellchecker import SpellChecker
```

```python
spell = SpellChecker()
spell.unknown(["something", "is", "hapenning", "here"])  # {'hapenning'}
spell.correction("hapenning")  # 'happening'
```

If your code uses `import spellchecker`, write `import oxiport_pyspellchecker as spellchecker`.

## Speed

Median times with the English dictionary:

| Operation | pyspellchecker | oxiport | Speedup |
| --- | ---: | ---: | ---: |
| `correction`, 2 edits away | 641 ms | 6.14 ms | 104x |
| `correction`, 1 edit away | 0.439 ms | 0.0237 ms | 19x |
| `correction`, every word of a 1,000-word text | 65.8 ms | 7.97 ms | 8.2x |
| `unknown`, 1,000 words | 1.31 ms | 0.184 ms | 7.1x |
| `unknown`, 10,000 words | 16.3 ms | 2.85 ms | 5.7x |
| `add` a word, then `correction` 2 edits away | 663 ms | 68.9 ms | 9.6x |
| `add` a word, then `correction` 1 edit away | 25.8 ms | 18.2 ms | 1.4x |
| `edit_distance_2` | 149 ms | 84.7 ms | 1.8x |
| `SpellChecker()` | 148 ms | 87.7 ms | 1.7x |
| `correction` of a correct word | 0.0067 ms | 0.0058 ms | 1.2x |
| `edit_distance_1` | 0.131 ms | 0.124 ms | 1.1x |
| `word in spell` | 0.0007 ms | 0.0007 ms | 1x |

Measured on an Intel Core i5-13420H, Windows 11, CPython 3.12.15, pyspellchecker 0.9.1, on Dec 18, 2026. In the
1,000-word text, 1 word in 10 has two letters swapped. Run `pytest bench` to measure it yourself.

The first hard correction, and the first one after the dictionary changes, also builds a search index. That takes about
50 ms for English.

## Compatibility

All 59 tests of pyspellchecker 0.9.1 pass unmodified. Random dictionaries, words and edits are also compared with the
original on every change. [COMPAT.md](https://github.com/whoispasindu/Oxiport/blob/main/packages/pyspellchecker/COMPAT.md)
lists the known differences.

Wheels support CPython 3.9 and newer.

## Credits and license

The API, the bundled dictionaries and the fallback code come from
[pyspellchecker](https://github.com/barrust/pyspellchecker) by Tyler Barrus, based on
[Peter Norvig's spelling corrector](https://norvig.com/spell-correct.html). MIT license, the same as the original.
The notices of the Rust crates inside the compiled files are in `THIRD-PARTY-LICENSES.txt`.
