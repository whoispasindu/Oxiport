# oxiport-qrcode

A drop-in replacement for [qrcode](https://github.com/lincolnloop/python-qrcode) that makes QR codes in Rust. It has the
same functions, classes, image factories and pictures.

The [website](https://oxiport.whoispasindu.workers.dev/tools/qrcode/) shows every benchmark and the main differences.

```sh
pip install "oxiport-qrcode[pil]"
```

```diff
-import qrcode
+import oxiport_qrcode as qrcode
```

```python
qrcode.make("https://example.com").save("code.png")

qr = qrcode.QRCode(error_correction=qrcode.ERROR_CORRECT_H)
qr.add_data("https://example.com")
qr.print_ascii()
```

As in the original, pictures need [Pillow](https://pypi.org/project/pillow/) (`pil`) or
[PyPNG](https://pypi.org/project/pypng/) (`png`), and SVG and text need nothing else. The command is `oxiport-qr`, with
the options of `qr`.

## Speed

| Operation | qrcode | oxiport | Speedup |
| --- | ---: | ---: | ---: |
| `get_matrix`, 1,500 letters | 78.5 ms | 0.546 ms | 140x |
| Draw with a square gradient | 166 ms | 2.15 ms | 77x |
| Draw with a horizontal gradient | 158 ms | 2.06 ms | 77x |
| Draw with a round gradient | 171 ms | 2.24 ms | 76x |
| `get_matrix`, a link | 3.56 ms | 0.0495 ms | 72x |
| `make` and `get_ascii` | 3.86 ms | 0.0553 ms | 70x |
| `make` | 3.96 ms | 0.221 ms | 18x |
| `make` with `SvgPathImage` | 5.2 ms | 0.391 ms | 13x |
| Draw rounded shapes | 4.27 ms | 0.51 ms | 8.4x |
| `make` and save a PNG file | 4.56 ms | 0.787 ms | 5.8x |
| `make` with `SvgImage` | 8.85 ms | 2.31 ms | 3.8x |
| Draw circles | 1.1 ms | 0.475 ms | 2.3x |
| Draw small squares | 0.843 ms | 0.487 ms | 1.7x |
| Draw squares | 0.805 ms | 0.526 ms | 1.5x |
| `make` with `PyPNGImage` and save a file | 11.3 ms | 7.85 ms | 1.4x |
| `get_matrix` of a subclass with its own `map_data` | 3.54 ms | 3.63 ms | 0.98x |
| Start Python and import the library | 105 ms | 112 ms | 0.93x |

Measured on an Intel Core i5-13420H, Windows 11, CPython 3.12.15, qrcode 8.3.1, on Dec 24, 2026. Run `pytest bench` to
measure it yourself. Both libraries ran on the same processor cores, and the table shows the lower of two runs. The link
has 54 characters. The rows that start with "Draw" use `StyledPilImage` and a symbol that is ready.

The more pixels Pillow has to make and save, the less there is to gain. Subclasses that replace a part of the work run in
Python, at about the original's speed.

## Compatibility

The original's own tests also pass here, unmodified. Random symbols, images and all 40 versions are compared with the
original on every change, pixel for pixel.
[COMPAT.md](https://github.com/whoispasindu/Oxiport/blob/main/packages/qrcode/COMPAT.md) lists the known differences.

Wheels support CPython 3.10 and newer, like the original.

## Credits and license

The API and the Python code come from [qrcode](https://github.com/lincolnloop/python-qrcode) by Lincoln Loop and
contributors. It is based on pyqrnative by Sam Curren, a translation of QRCode for JavaScript by Kazuhiko Arase. BSD
3-Clause license, see [LICENSE](LICENSE).

The word "QR Code" is a registered trademark of DENSO WAVE INCORPORATED.
