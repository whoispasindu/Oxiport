"""In-memory EXIF and container sample builders for testing."""

from __future__ import annotations

import struct
import zlib
from collections.abc import Callable
from typing import Any

TINY_JPEG_THUMBNAIL = b"\xff\xd8\xff\xe0\x00\x10JFIF\x00\x01\x01\x00\x00\x01\x00\x01\x00\x00\xff\xd9"


class RawPointer:
    def __init__(self, count: int, offset: int) -> None:
        self.count = count
        self.offset = offset


def pack_field(endian: str, field_type: int, values: Any) -> tuple[int, bytes]:
    fmt = "<" if endian == "I" else ">"
    if field_type == 1:
        raw = bytes(values)
        return len(raw), raw
    if field_type == 2:
        raw = values.encode("utf-8") + b"\x00" if isinstance(values, str) else bytes(values)
        return len(raw), raw
    if field_type == 3:
        return len(values), struct.pack(f"{fmt}{len(values)}H", *values)
    if field_type == 4:
        return len(values), struct.pack(f"{fmt}{len(values)}I", *values)
    if field_type == 5:
        raw = b"".join(struct.pack(f"{fmt}II", num, den) for num, den in values)
        return len(values), raw
    if field_type == 6:
        return len(values), struct.pack(f"{fmt}{len(values)}b", *values)
    if field_type == 7:
        raw = values.encode("ascii") if isinstance(values, str) else bytes(values)
        return len(raw), raw
    if field_type == 8:
        return len(values), struct.pack(f"{fmt}{len(values)}h", *values)
    if field_type == 9:
        return len(values), struct.pack(f"{fmt}{len(values)}i", *values)
    if field_type == 10:
        raw = b"".join(struct.pack(f"{fmt}ii", num, den) for num, den in values)
        return len(values), raw
    if field_type == 11:
        return len(values), struct.pack(f"{fmt}{len(values)}f", *values)
    if field_type == 12:
        return len(values), struct.pack(f"{fmt}{len(values)}d", *values)
    if field_type == 13:
        return len(values), struct.pack(f"{fmt}{len(values)}I", *values)
    raise ValueError(f"Unsupported field type: {field_type}")


class TiffBlock:
    def __init__(self, endian: str = "I") -> None:
        self.endian = endian
        self.fmt = "<" if endian == "I" else ">"
        magic = b"II" if endian == "I" else b"MM"
        self.buf = bytearray(magic + struct.pack(f"{self.fmt}HI", 42, 0))

    def reserve(self, size: int) -> int:
        offset = len(self.buf)
        self.buf.extend(b"\x00" * size)
        return offset

    def append(self, data: bytes) -> int:
        offset = len(self.buf)
        self.buf.extend(data)
        return offset

    def patch_u32(self, pos: int, value: int) -> None:
        self.buf[pos : pos + 4] = struct.pack(f"{self.fmt}I", value)

    def write_ifd(
        self,
        entries: list[tuple[int, int, Any]],
        next_ifd: int = 0,
        *,
        endian: str | None = None,
        pointer_base: int = 0,
    ) -> int:
        use_endian = self.endian if endian is None else endian
        fmt = "<" if use_endian == "I" else ">"
        ifd_offset = self.reserve(2 + 12 * len(entries) + 4)
        self.buf[ifd_offset : ifd_offset + 2] = struct.pack(f"{fmt}H", len(entries))
        for index, (tag, field_type, values) in enumerate(entries):
            entry_pos = ifd_offset + 2 + 12 * index
            if isinstance(values, RawPointer):
                count = values.count
                value_field = struct.pack(f"{fmt}I", values.offset - pointer_base)
            else:
                count, raw = pack_field(use_endian, field_type, values)
                if len(raw) <= 4:
                    value_field = raw.ljust(4, b"\x00")
                else:
                    data_offset = self.append(raw)
                    value_field = struct.pack(f"{fmt}I", data_offset - pointer_base)
            self.buf[entry_pos : entry_pos + 12] = struct.pack(f"{fmt}HHI", tag, field_type, count) + value_field
        next_pos = ifd_offset + 2 + 12 * len(entries)
        self.buf[next_pos : next_pos + 4] = struct.pack(f"{fmt}I", next_ifd)
        return ifd_offset

    def finish(self, first_ifd: int) -> bytes:
        self.patch_u32(4, first_ifd)
        return bytes(self.buf)


def build_tiff(
    endian: str = "I",
    *,
    make: str = "OxiCamera",
    model: str = "Model-1",
    include_all_types: bool = False,
    include_gps: bool = True,
    include_interop: bool = True,
    include_thumbnail: bool = True,
    makernote_writer: Callable[[TiffBlock], RawPointer] | None = None,
    extra_image_entries: list[tuple[int, int, Any]] | None = None,
    extra_exif_entries: list[tuple[int, int, Any]] | None = None,
) -> bytes:
    block = TiffBlock(endian)

    interop_off = 0
    if include_interop:
        interop_off = block.write_ifd(
            [
                (0x0001, 2, "R98"),
                (0x0002, 7, b"0100"),
            ]
        )

    gps_off = 0
    if include_gps:
        gps_off = block.write_ifd(
            [
                (0x0000, 1, [2, 3, 0, 0]),
                (0x0001, 2, "N"),
                (0x0002, 5, [(37, 1), (46, 1), (2964, 100)]),
                (0x0003, 2, "W"),
                (0x0004, 5, [(122, 1), (25, 1), (984, 100)]),
                (0x0005, 1, [0]),
                (0x0006, 5, [(15, 1)]),
                (0x001D, 2, "2024:05:06"),
            ]
        )

    thumb_ifd_off = 0
    if include_thumbnail:
        thumb_blob_off = block.append(TINY_JPEG_THUMBNAIL)
        thumb_ifd_off = block.write_ifd(
            [
                (0x0103, 3, [6]),
                (0x0201, 4, [thumb_blob_off]),
                (0x0202, 4, [len(TINY_JPEG_THUMBNAIL)]),
            ]
        )

    exif_entries: list[tuple[int, int, Any]] = [
        (0x829A, 5, [(1, 200)]),
        (0x829D, 5, [(28, 10)]),
        (0x8822, 3, [3]),
        (0x8827, 3, [100]),
        (0x9000, 7, b"0230"),
        (0x9003, 2, "2024:05:06 12:34:56"),
        (0x9204, 10, [(-1, 3)]),
        (0x9209, 3, [16]),
        (0x920A, 5, [(50, 1)]),
    ]
    if makernote_writer is not None:
        exif_entries.append((0x927C, 7, makernote_writer(block)))
    exif_entries.extend(
        [
            (0x9286, 7, b"ASCII\x00\x00\x00Sample comment"),
            (0xA000, 7, b"0100"),
            (0xA001, 3, [1]),
            (0xA002, 4, [1920]),
            (0xA003, 4, [1080]),
        ]
    )
    if include_interop:
        exif_entries.append((0xA005, 4, [interop_off]))
    if include_all_types:
        exif_entries.extend(
            [
                (0xA404, 5, [(0, 0)]),
                (0xC701, 6, [-5, 0, 12]),
                (0xC702, 8, [-1234, 567]),
                (0xC703, 9, [-100000]),
                (0xC704, 11, [1.5]),
                (0xC705, 12, [-2.25]),
                (0xC706, 13, [64]),
                (0xC707, 7, bytes(range(60))),
            ]
        )
    if extra_exif_entries:
        exif_entries.extend(extra_exif_entries)
    exif_entries.sort(key=lambda item: item[0])
    exif_off = block.write_ifd(exif_entries)

    image_entries: list[tuple[int, int, Any]] = [
        (0x0100, 3, [1920]),
        (0x0101, 3, [1080]),
        (0x0102, 3, [8, 8, 8]),
        (0x010F, 2, make),
        (0x0110, 2, model),
        (0x0112, 3, [1]),
        (0x011A, 5, [(72, 1)]),
        (0x011B, 5, [(72, 1)]),
        (0x0128, 3, [2]),
        (0x0132, 2, "2024:05:06 12:34:56"),
        (0x8769, 4, [exif_off]),
    ]
    if include_gps:
        image_entries.append((0x8825, 4, [gps_off]))
    if extra_image_entries:
        image_entries.extend(extra_image_entries)
    image_entries.sort(key=lambda item: item[0])
    first_ifd = block.write_ifd(image_entries, next_ifd=thumb_ifd_off)
    return block.finish(first_ifd)


def _write_nikon_type1(block: TiffBlock) -> RawPointer:
    mn_start = block.append(b"Nikon\x00\x01\x00")
    block.write_ifd(
        [
            (0x0003, 3, [3]),
            (0x0004, 3, [1]),
            (0x0005, 3, [0]),
            (0x0006, 3, [5]),
            (0x0007, 3, [2]),
            (0x0008, 2, "NIKON-T1"),
        ],
        pointer_base=0,
    )
    return RawPointer(len(block.buf) - mn_start, mn_start)


def _write_nikon_type2_labeled(block: TiffBlock) -> RawPointer:
    mn_start = block.append(b"Nikon\x00\x02\x10\x00\x00")
    magic = b"II" if block.endian == "I" else b"MM"
    inner_base = block.append(magic + struct.pack(f"{block.fmt}HI", 42, 8))
    block.write_ifd(
        [
            (0x0001, 7, b"0210"),
            (0x0004, 2, "FINE   "),
            (0x000D, 7, bytes([252, 1, 6, 0])),
            (0x000E, 7, bytes([2, 1, 12, 0])),
            (0x001E, 3, [1]),
            (0x0087, 1, [9]),
            (0x0093, 3, [3]),
        ],
        pointer_base=inner_base,
    )
    return RawPointer(len(block.buf) - mn_start, mn_start)


def _write_nikon_type2_unlabeled(block: TiffBlock) -> RawPointer:
    mn_start = block.write_ifd(
        [
            (0x0001, 7, b"0100"),
            (0x0003, 2, "COLOR"),
            (0x0004, 2, "FINE   "),
            (0x001E, 3, [2]),
            (0x0087, 1, [0]),
        ],
        pointer_base=0,
    )
    return RawPointer(len(block.buf) - mn_start, mn_start)


def _write_olympus(block: TiffBlock) -> RawPointer:
    mn_start = block.append(b"OLYMP\x00\x01\x00")
    block.write_ifd(
        [
            (0x0200, 4, [0, 1, 0]),
            (0x0201, 3, [2]),
            (0x0202, 3, [1]),
            (0x0203, 3, [0]),
            (0x0209, 7, b"OLYMPUS\x00"),
            (0x1004, 3, [2]),
        ],
        pointer_base=0,
    )
    return RawPointer(len(block.buf) - mn_start, mn_start)


def _write_casio(block: TiffBlock) -> RawPointer:
    mn_start = block.write_ifd(
        [
            (0x0001, 3, [1]),
            (0x0002, 3, [3]),
            (0x0003, 3, [2]),
            (0x0004, 3, [1]),
            (0x0007, 3, [3]),
            (0x0014, 3, [100]),
            (0x0015, 2, "20200101"),
        ],
        pointer_base=0,
    )
    return RawPointer(len(block.buf) - mn_start, mn_start)


def _make_sony_writer(pad_to: int = 0) -> Callable[[TiffBlock], RawPointer]:
    def _write_sony(block: TiffBlock) -> RawPointer:
        mn_start = block.write_ifd(
            [
                (0x0102, 4, [2]),
                (0x0115, 4, [0x10]),
                (0x2002, 4, [5]),
                (0xB001, 3, [363]),
                (0xB020, 2, "Standard"),
                (0xB048, 8, [-2]),
            ],
            pointer_base=0,
        )
        current_len = len(block.buf) - mn_start
        if pad_to > current_len:
            block.reserve(pad_to - current_len)
        return RawPointer(len(block.buf) - mn_start, mn_start)

    return _write_sony


def _write_fujifilm(block: TiffBlock) -> RawPointer:
    mn_start = block.append(b"FUJIFILM\x0c\x00\x00\x00")
    block.write_ifd(
        [
            (0x0000, 7, b"0130"),
            (0x0010, 2, "FUJI123456"),
            (0x1000, 2, "FINE   "),
            (0x1001, 3, [3]),
            (0x1002, 3, [0x100]),
            (0x1031, 3, [256]),
        ],
        endian="I",
        pointer_base=mn_start,
    )
    return RawPointer(len(block.buf) - mn_start, mn_start)


def _write_apple(block: TiffBlock) -> RawPointer:
    magic = b"II" if block.endian == "I" else b"MM"
    mn_start = block.append(b"Apple iOS\x00\x00\x01" + magic)
    inner_base = len(block.buf)
    block.write_ifd(
        [
            (0x0001, 9, [11]),
            (0x0004, 9, [1]),
            (0x000A, 9, [3]),
            (0x0014, 9, [10]),
            (0x0015, 2, "apple-id-123"),
            (0x002E, 9, [1]),
        ],
        pointer_base=inner_base,
    )
    return RawPointer(len(block.buf) - mn_start, mn_start)


def _write_dji(block: TiffBlock) -> RawPointer:
    mn_start = len(block.buf)
    block.write_ifd(
        [
            (0x01, 2, "DJI"),
            (0x03, 11, [1.25]),
            (0x04, 11, [-0.5]),
            (0x06, 11, [-5.5]),
            (0x07, 11, [90.0]),
            (0x08, 11, [0.25]),
        ],
        endian="I",
        pointer_base=mn_start,
    )
    return RawPointer(len(block.buf) - mn_start, mn_start)


def _write_canon(block: TiffBlock) -> RawPointer:
    cam_settings = [84] + [0] * 41
    cam_settings[1] = 2
    cam_settings[3] = 3
    cam_settings[4] = 1
    cam_settings[7] = 0
    cam_settings[9] = 1
    cam_settings[11] = 1
    cam_settings[13] = 0
    cam_settings[14] = 1
    cam_settings[15] = 0xFFFF
    cam_settings[16] = 17
    cam_settings[17] = 3
    cam_settings[18] = 1
    cam_settings[19] = 0x3003
    cam_settings[20] = 3
    cam_settings[22] = 1
    cam_settings[23] = 50
    cam_settings[24] = 50
    cam_settings[25] = 1
    cam_settings[26] = 56
    cam_settings[27] = 256
    cam_settings[29] = 3
    cam_settings[33] = 0
    cam_settings[34] = 1
    cam_settings[41] = 0x500

    focal_length = [6, 2, 50]

    shot_info = [40] + [0] * 19
    shot_info[1] = 100
    shot_info[2] = 100
    shot_info[7] = 1
    shot_info[12] = 153
    shot_info[15] = 0x000C
    shot_info[18] = 1
    shot_info[19] = 250

    cam_info = bytearray(212)
    cam_info[23] = 150
    cam_info[204:208] = struct.pack("<L", 101)
    cam_info[208:210] = struct.pack("<H", 41)

    af_info = [26, 9, 9, 4368, 2912, 4368, 2912, 100, 100, 0, 0, 1, 0]
    af_info_2 = [12, 0, 2, 9, 9, 4368]

    file_info = [52] + [0] * 25
    file_info[1] = 1001
    file_info[3] = 1
    file_info[6] = 3
    file_info[8] = 2
    file_info[15] = 1
    file_info[19] = 1

    mn_start = block.write_ifd(
        [
            (0x0001, 3, cam_settings),
            (0x0002, 3, focal_length),
            (0x0004, 3, shot_info),
            (0x0006, 2, "IMG:EOS 5D JPEG"),
            (0x0007, 2, "Firmware 1.1.1"),
            (0x000D, 1, bytes(cam_info)),
            (0x0010, 4, [0x80000213]),
            (0x0012, 3, af_info),
            (0x0026, 3, af_info_2),
            (0x0093, 3, file_info),
            (0x0095, 2, "EF50mm f/1.8"),
        ],
        pointer_base=0,
    )
    return RawPointer(len(block.buf) - mn_start, mn_start)


def wrap_jpeg(
    tiff: bytes,
    *,
    jfif: bool = False,
    app2: bool = False,
    app14: bool = False,
    ducky: bool = False,
) -> bytes:
    parts = [b"\xff\xd8"]
    if jfif:
        jfif_payload = b"JFIF\x00\x01\x01\x00\x00\x01\x00\x01\x00\x00"
        parts.append(b"\xff\xe0" + struct.pack(">H", len(jfif_payload) + 2) + jfif_payload)
    if app2:
        app2_payload = b"ICC_PROFILE\x00\x01\x01"
        parts.append(b"\xff\xe2" + struct.pack(">H", len(app2_payload) + 2) + app2_payload)
    if app14:
        app14_payload = b"Adobe\x00\x64\x00\x00\x00\x00\x00"
        parts.append(b"\xff\xee" + struct.pack(">H", len(app14_payload) + 2) + app14_payload)
    if ducky:
        ducky_payload = b"Ducky\x00\x01\x00"
        parts.append(b"\xff\xec" + struct.pack(">H", len(ducky_payload) + 2) + ducky_payload)
    app1_payload = b"Exif\x00\x00" + tiff
    parts.append(b"\xff\xe1" + struct.pack(">H", len(app1_payload) + 2) + app1_payload)
    parts.append(b"\xff\xdb\x00\x04\x00\x00\xff\xd9")
    return b"".join(parts)


def wrap_jpeg_exif_like(tiff: bytes, marker: int, label: bytes) -> bytes:
    header = b"\xff\xd8\xff\xdb" + bytes([0xFF, marker]) + struct.pack(">H", len(tiff) + 8) + label + b"\x00"
    return header + tiff + b"\xff\xd9"


def wrap_jpeg_no_exif() -> bytes:
    return b"\xff\xd8\xff\xdb\x00\x04\x00\x00\xff\xd9"


def _png_chunk(kind: bytes, payload: bytes) -> bytes:
    crc = zlib.crc32(kind + payload) & 0xFFFFFFFF
    return struct.pack(">I", len(payload)) + kind + payload + struct.pack(">I", crc)


def wrap_png(tiff: bytes | None) -> bytes:
    ihdr = struct.pack(">IIBBBBB", 1, 1, 8, 2, 0, 0, 0)
    chunks = [b"\x89PNG\r\n\x1a\n", _png_chunk(b"IHDR", ihdr)]
    if tiff is not None:
        chunks.append(_png_chunk(b"eXIf", tiff))
    chunks.append(_png_chunk(b"IEND", b""))
    return b"".join(chunks)


def wrap_webp(tiff: bytes) -> bytes:
    vp8x_payload = b"\x08" + b"\x00" * 9
    vp8x = b"VP8X" + struct.pack("<I", len(vp8x_payload)) + vp8x_payload
    iccp = b"ICCP" + struct.pack("<I", 4) + b"\x00\x00\x00\x00"
    exif_payload = b"Exif\x00\x00" + tiff
    if len(exif_payload) % 2:
        exif_payload += b"\x00"
    exif = b"EXIF" + struct.pack("<I", len(exif_payload)) + exif_payload
    body = b"WEBP" + vp8x + iccp + exif
    return b"RIFF" + struct.pack("<I", len(body)) + body


def _iso_box(kind: bytes, payload: bytes) -> bytes:
    return struct.pack(">I", len(payload) + 8) + kind + payload


def _iso_full_box(kind: bytes, version: int, flags: int, payload: bytes) -> bytes:
    return _iso_box(kind, struct.pack(">I", (version << 24) | flags) + payload)


def wrap_heic(tiff: bytes, *, brand: bytes = b"heic", zero_offset: bool = False) -> bytes:
    ftyp = _iso_box(b"ftyp", brand + struct.pack(">I", 0) + b"mif1" + brand)
    hdlr = _iso_full_box(b"hdlr", 0, 0, b"\x00" * 4 + b"pict" + b"\x00" * 12 + b"\x00")
    infe_img = _iso_full_box(b"infe", 2, 0, struct.pack(">HH", 1, 0) + b"hvc1" + b"\x00")
    infe_exif = _iso_full_box(b"infe", 2, 0, struct.pack(">HH", 2, 0) + b"Exif" + b"Exif\x00")
    iinf = _iso_full_box(b"iinf", 0, 0, struct.pack(">H", 2) + infe_img + infe_exif)
    exif_item = struct.pack(">I", 0) + tiff if zero_offset else struct.pack(">I", 6) + b"Exif\x00\x00" + tiff

    def _build_iloc(extent_offset: int) -> bytes:
        body = struct.pack(">BBHHHHII", 0x44, 0x00, 1, 2, 0, 1, extent_offset, len(exif_item))
        return _iso_full_box(b"iloc", 0, 0, body)

    dummy_meta = _iso_full_box(b"meta", 0, 0, hdlr + iinf + _build_iloc(0))
    extent_offset = len(ftyp) + len(dummy_meta) + 8
    meta = _iso_full_box(b"meta", 0, 0, hdlr + iinf + _build_iloc(extent_offset))
    mdat = _iso_box(b"mdat", exif_item)
    return ftyp + meta + mdat


def wrap_jxl(tiff: bytes) -> bytes:
    sig = b"\x00\x00\x00\x0cJXL \x0d\x0a\x87\x0a"
    ftyp = _iso_box(b"ftyp", b"jxl " + struct.pack(">I", 0) + b"jxl ")
    exif = _iso_box(b"Exif", struct.pack(">I", 0) + tiff)
    return sig + ftyp + exif


def build_big_sony_jpeg(makernote_size: int = 40000) -> bytes:
    tiff = build_tiff("I", make="SONY", model="ILCE-7M3", makernote_writer=_make_sony_writer(makernote_size))
    return wrap_jpeg(tiff, jfif=True)


_TIFF_LE = build_tiff("I", include_all_types=True)
_TIFF_BE = build_tiff("M", include_all_types=True)

SAMPLES: dict[str, bytes] = {
    "tiff_le": _TIFF_LE,
    "tiff_be": _TIFF_BE,
    "jpeg_le": wrap_jpeg(_TIFF_LE),
    "jpeg_be": wrap_jpeg(_TIFF_BE),
    "jpeg_jfif": wrap_jpeg(_TIFF_LE, jfif=True),
    "jpeg_app2": wrap_jpeg(_TIFF_LE, app2=True),
    "jpeg_app14": wrap_jpeg(_TIFF_LE, app14=True),
    "jpeg_ducky": wrap_jpeg(_TIFF_LE, ducky=True),
    "jpeg_ducky_header": wrap_jpeg_exif_like(_TIFF_LE, 0xEC, b"Ducky"),
    "jpeg_adobe_header": wrap_jpeg_exif_like(_TIFF_LE, 0xEE, b"Adobe"),
    "jpeg_no_exif": wrap_jpeg_no_exif(),
    "png_le": wrap_png(_TIFF_LE),
    "png_be": wrap_png(_TIFF_BE),
    "png_no_exif": wrap_png(None),
    "webp_le": wrap_webp(_TIFF_LE),
    "webp_be": wrap_webp(_TIFF_BE),
    "heic_le": wrap_heic(_TIFF_LE, brand=b"heic"),
    "heic_be": wrap_heic(_TIFF_BE, brand=b"avif"),
    "heic_tiff": wrap_heic(_TIFF_LE, brand=b"mif1", zero_offset=True),
    "jxl_le": wrap_jxl(_TIFF_LE),
    "jxl_be": wrap_jxl(_TIFF_BE),
    "makernote_nikon_type1": build_tiff("I", make="NIKON CORPORATION", makernote_writer=_write_nikon_type1),
    "makernote_nikon_type2_labeled_le": build_tiff(
        "I", make="NIKON CORPORATION", makernote_writer=_write_nikon_type2_labeled
    ),
    "makernote_nikon_type2_labeled_be": build_tiff(
        "M", make="NIKON CORPORATION", makernote_writer=_write_nikon_type2_labeled
    ),
    "makernote_nikon_type2_unlabeled": build_tiff("I", make="NIKON", makernote_writer=_write_nikon_type2_unlabeled),
    "makernote_olympus": build_tiff("I", make="OLYMPUS CORPORATION", makernote_writer=_write_olympus),
    "makernote_casio": build_tiff("I", make="CASIO COMPUTER CO.,LTD", makernote_writer=_write_casio),
    "makernote_sony": build_tiff("I", make="SONY", model="ILCE-7M3", makernote_writer=_make_sony_writer()),
    "makernote_fujifilm_le": build_tiff("I", make="FUJIFILM", makernote_writer=_write_fujifilm),
    "makernote_fujifilm_be": build_tiff("M", make="FUJIFILM", makernote_writer=_write_fujifilm),
    "makernote_apple_le": build_tiff("I", make="Apple", model="iPhone 15", makernote_writer=_write_apple),
    "makernote_apple_be": build_tiff("M", make="Apple", model="iPhone 15", makernote_writer=_write_apple),
    "makernote_dji_le": build_tiff("I", make="DJI", model="FC3582", makernote_writer=_write_dji),
    "makernote_dji_be": build_tiff("M", make="DJI", model="FC3582", makernote_writer=_write_dji),
    "makernote_canon_le": build_tiff("I", make="Canon", model="Canon EOS 5D", makernote_writer=_write_canon),
    "makernote_canon_be": build_tiff("M", make="Canon", model="Canon EOS 5D", makernote_writer=_write_canon),
}
