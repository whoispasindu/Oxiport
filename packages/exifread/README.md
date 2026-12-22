# oxiport-exifread

A drop-in replacement for [ExifRead](https://github.com/ianare/exif-py) with its core written in Rust. It reads the same
tags from the same photo formats (JPEG, TIFF, RAW, HEIC, AVIF, WebP, PNG and JPEG XL) and returns the same objects.
A typical photo is read about 8 times faster, and photos with large camera notes over 100 times faster.

The [website](https://oxiport.whoispasindu.workers.dev/tools/exifread/) shows every benchmark and the main differences.

```sh
pip install oxiport-exifread
```

```diff
-import exifread
+import oxiport_exifread as exifread
```

```python
with open("photo.jpg", "rb") as file:
    tags = exifread.process_file(file)

print(tags["EXIF DateTimeOriginal"])  # 2008:05:30 15:56:01
```

## Speed

| Operation | ExifRead | oxiport | Speedup |
| --- | ---: | ---: | ---: |
| Read a Sony A7 III raw photo, 157 tags | 91.3 ms | 0.237 ms | 385x |
| Read a Sony α58 JPEG, 186 tags | 527 ms | 2.45 ms | 215x |
| Read a Konica Minolta JPEG, 57 tags | 18.9 ms | 0.151 ms | 125x |
| Read an iPhone 13 HEIC photo, 93 tags | 2.21 ms | 0.093 ms | 24x |
| Read a Canon 40D JPEG, 51 tags | 0.447 ms | 0.0484 ms | 9.2x |
| Read a Pentax K10D JPEG, 42 tags | 0.224 ms | 0.0348 ms | 6.4x |
| Read the Pentax photo with `builtin_types=True` | 0.243 ms | 0.0264 ms | 9.2x |
| Read a Nikon D70 JPEG, 32 tags | 0.161 ms | 0.0295 ms | 5.5x |
| Read a small JPEG with 5 tags | 0.0285 ms | 0.0085 ms | 3.4x |
| Read a JPEG without EXIF | 0.0043 ms | 0.005 ms | 0.86x |
| Read the Pentax photo from a custom file class | 0.216 ms | 0.22 ms | 0.98x |
| Read 113 sample photos from opened files | 4880 ms | 22.8 ms | 214x |
| Read 113 sample photos from memory | 583 ms | 21 ms | 28x |

Measured on an Intel Core i5-13420H, Windows 11, CPython 3.12.15, ExifRead 3.5.1, on Dec 21, 2026. Run
`pytest bench` to measure it yourself. Both libraries ran on the same processor cores.

The original reads the camera maker's private notes one byte at a time, so it is slowest on photos with large notes. It
does this faster from memory (`io.BytesIO`) than from an opened file, so the gain is smaller there.

## Compatibility

All 31 tests of ExifRead 3.5.1 pass unmodified. Its 113 sample photos and randomly damaged files are also compared with
the original on every change.
[COMPAT.md](https://github.com/whoispasindu/Oxiport/blob/main/packages/exifread/COMPAT.md) lists the known differences.

Wheels support CPython 3.9 and newer.

The command line tool is `oxiport-exifread photo.jpg`, or `python -m oxiport_exifread photo.jpg`.

## Credits and license

The API, the tag tables and the fallback code come from [ExifRead](https://github.com/ianare/exif-py) by Gene Cash,
Ianaré Sévi and contributors.

Released under the BSD 3-Clause license, the same as the original. The notices of the Rust crates inside the compiled
files are in `THIRD-PARTY-LICENSES.txt`.
