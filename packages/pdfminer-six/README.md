# oxiport-pdfminer-six

A Rust-powered replacement for [pdfminer.six](https://github.com/pdfminer/pdfminer.six) 20260107.
Extract text from PDF files or inspect their pages, lines, fonts and letter positions.

The [website](https://oxiport.whoispasindu.workers.dev/tools/pdfminer-six/) shows every benchmark and the main differences.

```sh
pip install oxiport-pdfminer-six
```

```diff
-from pdfminer.high_level import extract_text
+from oxiport_pdfminer.high_level import extract_text
```

```python
print(extract_text("paper.pdf", maxpages=1))
```

For page objects, use `from oxiport_pdfminer.high_level import extract_pages`.
The commands are `oxiport-pdf2txt` and `oxiport-dumppdf`.
Install the `image` extra for Pillow support. Wheels require CPython 3.10 or later.

## Speed

| Operation | pdfminer.six | oxiport | Speedup |
| --- | ---: | ---: | ---: |
| Read a ToUnicode table with 5,000 entries | 41.5 ms | 3.66 ms | 11x |
| `extract_text()` of a page with 50 lines | 17.7 ms | 1.63 ms | 10x |
| Layout analysis of 50 lines | 5.38 ms | 0.73 ms | 7.3x |
| `extract_text()` of a page with 12 lines | 4.55 ms | 0.683 ms | 6.6x |
| Open a PDF with 5,000 objects | 5.24 ms | 0.885 ms | 5.9x |
| `extract_pages()` of a page with 50 lines | 16.7 ms | 4.38 ms | 3.8x |
| `extract_pages()` of a page with 12 lines | 4.28 ms | 1.34 ms | 3.1x |
| `extract_pages()` of 10,000 lines and rectangles | 314 ms | 124 ms | 2.5x |
| Run a page's commands without output | 0.915 ms | 0.4 ms | 2.2x |
| `extract_text()` of a page with one line | 0.781 ms | 0.397 ms | 1.9x |
| Open a small PDF | 0.0749 ms | 0.0587 ms | 1.2x |

Median times on an Intel Core i5-13420H with CPython 3.12, the lower speedup of two runs. The benchmarks build PDFs in
memory. In pdfminer.six's own sample files, `extract_text()` was 2.4x to 7.2x as fast on the 14 slowest ones. Very small
files gain little, and the slowest result among all samples was 1x.

## What runs in Rust

Rust reads PDF tokens, builds arrays and dictionaries, and groups drawing and text commands for the interpreter.
It reads standard cross-reference rows and ToUnicode tables. It also processes Arcfour streams.

Rust positions letters, inserts spaces, finds lines and text boxes, and orders the boxes.
The text converter can keep the letters in Rust until it writes the text.
Page extraction returns the usual Python objects.

Python opens documents, resolves references, manages fonts and executes the commands.
It handles inline images, unusual tokens and custom methods.

## Compatibility

The package includes the original CMap data. Tests use generated PDFs and optionally the upstream sample collection.
[COMPAT.md](https://github.com/whoispasindu/Oxiport/blob/main/packages/pdfminer-six/COMPAT.md) describes
reading order, fallbacks and test results.

## Credits and license

The Python code, data, tests and API come from pdfminer.six by Yusuke Shinyama, Philippe Guglielmetti,
Pieter Marsman and the pdfminer.six contributors. Both projects use the MIT license.
See `LICENSE` and `THIRD-PARTY-LICENSES.txt` for the notices.
