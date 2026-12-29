# oxiport-sacrebleu

A drop-in replacement for [sacrebleu](https://github.com/mjpost/sacrebleu) 2.6.0 that runs tokenization, n-gram
counting, and TER edit distance in Rust.

```sh
pip install oxiport-sacrebleu
```

```diff
-from sacrebleu.metrics import BLEU, CHRF, TER
+from oxiport_sacrebleu.metrics import BLEU, CHRF, TER
```

```python
refs = [["The dog bit the man.", "It was not unexpected."]]
hyps = ["The dog bit the man.", "It wasn't surprising."]
print(BLEU().corpus_score(hyps, refs))
```

Install optional Japanese or Korean tokenizer dependencies with `pip install "oxiport-sacrebleu[ja]"` or
`pip install "oxiport-sacrebleu[ko]"`. Run `oxiport-sacrebleu` or `python -m oxiport_sacrebleu` from the command line.
The [package page](https://oxiport.whoispasindu.workers.dev/tools/sacrebleu/) has the release details.

## Speed

| Operation | sacrebleu | oxiport | Speedup |
| --- | ---: | ---: | ---: |
| Corpus BLEU, 200 sentences | 15 ms | 3.16 ms | 4.8x |
| Corpus BLEU, 2,000 sentences | 163 ms | 33.8 ms | 4.8x |
| Corpus BLEU with cached references, 200 sentences | 5.55 ms | 0.728 ms | 7.6x |
| Corpus BLEU with cached references, 2,000 sentences | 59.3 ms | 9.16 ms | 6.5x |
| Corpus chrF, 200 sentences | 67.9 ms | 13.8 ms | 4.9x |
| Corpus chrF, 2,000 sentences | 758 ms | 137 ms | 5.5x |
| Corpus chrF++, 200 sentences | 75.9 ms | 15.1 ms | 5x |
| Corpus chrF++, 2,000 sentences | 807 ms | 159 ms | 5.1x |
| Corpus TER, 200 sentences | 287 ms | 4.7 ms | 61x |
| Corpus TER, 2,000 sentences | 2811 ms | 44.2 ms | 64x |
| Sentence BLEU | 0.027 ms | 0.0123 ms | 2.2x |

Median times on an Intel Core i5-13420H with CPython 3.12, the lower speedup of two runs. Tokenizers that stay in
Python, such as `intl` and `zh`, gain less: about 3.5x for a small corpus.

## Compatibility

The port keeps the original Python classes, scores, signatures, datasets, significance tests, and command line. Rust
computes segment statistics and reference caches for BLEU, chrF, chrF++, and TER, and falls back to the original Python
code for unusual inputs and errors. Wheels support CPython 3.9 and newer. [COMPAT.md](https://github.com/whoispasindu/Oxiport/blob/main/packages/sacrebleu/COMPAT.md) lists the cases that
stay in Python.

The API, Python code, and tests come from [sacrebleu](https://github.com/mjpost/sacrebleu) by Matt Post, Amazon,
Martin Popel, Ozan Caglayan, Memsource, Shujian Huang, and contributors. Both projects use the Apache-2.0 license.
Notices for Rust dependencies are in `THIRD-PARTY-LICENSES.txt`.
