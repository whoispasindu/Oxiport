# Compatibility with qrcode 8.3.1

The package ships the original's Python code, and Rust does the slow parts of it: choosing the version and the mask,
making the symbol, drawing its cells and colouring images. All upstream tests run unmodified in `tests/upstream`.

`tests/test_differential.py` compares random symbols, images and all 40 versions with the original: the modules, the
state of the objects, the pixels, the SVG text and the exceptions.

## Known differences

- **The command is called `oxiport-qr`**, so that both libraries can be installed at the same time. `python -m
  oxiport_qrcode` works too. Both print the version of the original, 8.3.1. Names of image factories that start with
  `qrcode.` are looked up in this package.
- **Changes that go around Python's normal ways.** The port notices a replaced or changed function, method, table or
  attribute, and then runs the original Python code. It does not notice a new `__code__` for a function, a changed
  attribute of a function, or other built-in functions put into `builtins` for the whole program.
- **Tracing.** Debuggers and profilers see `make`, `make_image` and `best_fit`, but not the methods that these call for an
  unchanged library.
- **Changes from another thread or from a callback.** A program that changes a symbol while another thread draws it may
  get another picture than with the original, which reads the modules one by one.
- **`__oxiport_version__`** is the version of the port.

## Slower paths

These give the same results using the original Python code, so they run at about the original's speed:

- your own subclass that replaces a method that Rust does the work of, for example `map_data` or `drawrect`, and your own
  module drawers
- colour masks of your own, and images of a subclass of Pillow's `Image`
- a cell drawer whose cells would end before they start, which some versions of Pillow refuse to draw
- modules that you filled with something other than `True`, `False` and `None`
- `PyPNGImage` still writes its file with PyPNG, and SVG images are still written by `lxml` or Python's `xml` module
- subinterpreters
