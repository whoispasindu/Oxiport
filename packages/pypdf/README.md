# oxiport-pypdf

A drop-in replacement for [pypdf](https://github.com/py-pdf/pypdf), which reads, splits, merges and extracts text from
PDF files. Rust extracts the text, reads the PDF objects and decodes the stream filters. The classes and functions are
the same as in the original.

The [website](https://oxiport.whoispasindu.workers.dev/tools/pypdf/) shows every benchmark and the main differences.

```sh
pip install oxiport-pypdf
```

```diff
-from pypdf import PdfReader, PdfWriter
+from oxiport_pypdf import PdfReader, PdfWriter
```

```python
from oxiport_pypdf import PdfReader

reader = PdfReader("document.pdf")
reader.pages[0].extract_text()
```

## Speed

| Operation | pypdf | oxiport | Speedup |
| --- | ---: | ---: | ---: |
| Undo a TIFF predictor, 100 kB | 8.13 ms | 0.112 ms | 72x |
| Decode ASCII85, 100 kB | 13.9 ms | 0.276 ms | 50x |
| Undo a PNG predictor, 100 kB | 8.53 ms | 0.195 ms | 43x |
| Decode RunLength, 100 kB | 1.4 ms | 0.0335 ms | 41x |
| Decode LZW, 100 kB | 6.81 ms | 0.197 ms | 34x |
| `extract_text()` of a page with 500 lines | 22 ms | 0.699 ms | 31x |
| `extract_text()` of a page with 50 lines | 2.38 ms | 0.118 ms | 20x |
| Read a ToUnicode range of 5,000 characters | 5.96 ms | 0.622 ms | 9.5x |
| `extract_text()` of a page with one line | 0.242 ms | 0.0521 ms | 4.6x |
| `ContentStream.operations`, 20,000 tokens | 23.5 ms | 5.43 ms | 4.3x |
| Open a PDF and read its 2,000 links | 119 ms | 43.4 ms | 2.7x |
| Open a small PDF and read its objects | 0.135 ms | 0.0681 ms | 1.9x |
| Copy a PDF with 2,000 links | 221 ms | 131 ms | 1.6x |
| `extract_text()` with a visitor function, 50 lines | 2.33 ms | 1.7 ms | 1.3x |
| Copy a small PDF | 0.308 ms | 0.23 ms | 1.3x |
| `extract_text()` in layout mode, 50 lines | 3.06 ms | 2.51 ms | 1.2x |
| Decode ASCIIHex, 100 kB | 0.188 ms | 0.189 ms | 1x |
| Read a small array with a comment | 0.007 ms | 0.0101 ms | 0.69x |
| Read an empty array | 0.0006 ms | 0.002 ms | 0.3x |

Median times on an Intel Core i5-13420H with CPython 3.12, the lower speedup of two runs. The benchmarks build their
PDFs in memory. On 128 real PDFs, from the tests of pypdf and pdfminer.six, reading the text was 5.3x as fast in total,
reading all objects 3.6x and copying 1.8x. None was slower. Files with little text or with encryption gain the least.
Layout mode, visitor functions and writing files are only a little faster. Reading an empty array, or a small one with a
comment in it, is slower, by less than 0.01 ms.

## What runs in Rust

- **Text extraction.** `page.extract_text()` runs a whole page in one step: the drawing commands, the fonts' character
  maps and widths, line breaks, spaces and right-to-left text. Python builds the fonts and reads the forms on a page.
- **Reading objects.** Object headers, arrays and dictionaries, literal strings and long comments.
- **Page commands.** `ContentStream.operations`, with the usual Python objects as operands.
- **Character maps.** The ranges and pairs of ToUnicode tables.
- **Stream filters.** LZW, ASCII85 and RunLength, and the PNG and TIFF predictors. `FlateDecode` still uses Python's
  `zlib`, and ASCIIHex still uses Python's `binascii`, which are written in C already.

Python does the rest with the original code: finding objects in a file, encryption, images, forms, writing files, text
in layout mode and text with visitor functions. The same code takes over when an input is unusual or broken, so the
results, warnings and errors stay the same.

## Use it with other packages

Other packages import `pypdf` itself. To let them use the port, give the port that name before you import them:

```python
import sys
import oxiport_pypdf

sys.modules["pypdf"] = oxiport_pypdf
```

## Optional extras

The same extras are available as in the original: `brotli`, `crypto`, `cryptodome`, `fonts`, `image`, `rtl_text` and
`full`.

## Compatibility

The 2,655 upstream tests of pypdf 7.4.2 that run without the internet pass here, unmodified.
[COMPAT.md](https://github.com/whoispasindu/Oxiport/blob/main/packages/pypdf/COMPAT.md) lists the known differences.

Wheels support CPython 3.10 and newer, like the original.

## Credits and license

The API, the Python code and the tests come from [pypdf](https://github.com/py-pdf/pypdf) by Mathieu Fenniak, Martin
Thoma, stefan6419846 and contributors.

Released under the BSD-3-Clause license, the same as the original. The notices of the Rust crates inside the compiled
files are in `THIRD-PARTY-LICENSES.txt`.
