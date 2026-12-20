# Compatibility with ExifRead 3.5.1

31 of 31 upstream tests pass. `tests/upstream/` is an unmodified copy of the tests at tag
[3.5.1](https://github.com/ianare/exif-py/tree/3.5.1/tests), plus a `conftest.py` that points `import exifread` at the
port. The sample photos are not in this repository because of their size (59 MB) and their own license (CC BY-SA). CI
downloads them, and `conftest.py` explains how to get them.

## Known differences

- **Version.** `__version__` describes the port. `__upstream_version__` is the version it matches.
- **Command line.** The command is `oxiport-exifread` instead of `EXIF.py`.
- **HEIC files.** The original keeps some data from the last HEIC or AVIF file it read and may use it for a damaged one.
  The port starts fresh for every file and raises `KeyError` if that data is missing.
- **Endless HEIC files.** A damaged HEIC, AVIF or JPEG XL file with a box of size 0 makes the original loop forever. The
  port raises `BadSize`.
- **Log records.** Messages, levels, order and the logger name (`exifread`) are the same. They are logged after the file
  is read, and fields such as `funcName` and `lineno` differ.
- **Replaced internals.** Entries you add or change in the tag dictionaries, such as `EXIF_TAGS`, are used. Assigning
  a new dictionary to one of those names, or replacing methods of `ExifHeader` or `IfdTag`, has no effect on files that
  Rust handles.
- **Changing files.** If something else changes the file while it is being read, the port may use the older content.
- **Leftover names.** The module does not have the original's `Dict` import or its private `_extract_xmp_data`, which
  is now `original.extract_xmp_data`.

## Untrusted files

Like the original, the port has no limit on how many tags or how much text a file may define. A file made for it can
still take much time and memory, so set your own limits for files from strangers.

## Slower paths

These give the same results using the original Python code, so they are not faster:

- file objects other than opened files, `io.BytesIO` and `tempfile` files, and any subclass of them
- photos with a tag that runs a function you added to a tag dictionary
- logging at the DEBUG level
- files that make the original raise an error
- uncompressed TIFF thumbnails
