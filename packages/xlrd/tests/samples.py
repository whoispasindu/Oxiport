"""Small BIFF streams and compound documents with known contents."""

from datetime import datetime
from io import BytesIO
from struct import pack, pack_into

import xlwt


def record(code, data=b""):
    return pack("<HH", code, len(data)) + data


def cell(code, row, col, data=b"", xf=0):
    return record(code, pack("<HHH", row, col, xf) + data)


def number(row, col, value):
    return cell(0x203, row, col, pack("<d", value))


def bof(version, kind):
    opcode = {20: 9, 30: 0x209, 40: 0x409}.get(version, 0x809)
    return record(opcode, pack("<4H", 0x600 if version == 80 else 0x500, kind, 100, 1993 if version == 50 else 1996))


def workbook(records, version=80, globals_=b""):
    eof = record(10)
    codepage = record(0x42, pack("<H", 1252 if version < 80 else 1200))
    sheet = bof(version, 16)
    if version < 50:
        return sheet + codepage + records + eof
    start = bof(version, 5) + codepage + globals_
    name = b"\0\0\x01" + (b"\0" if version == 80 else b"") + b"S"
    offset = len(start) + 8 + len(name) + len(eof)
    return start + record(0x85, pack("<I", offset) + name) + eof + sheet + records + eof


def early(version):
    if version == 20:
        records = record(3, pack("<HH3sd", 0, 0, bytes(3), -2.5))
        records += record(4, pack("<HH3sB", 0, 1, bytes(3), 3) + b"old")
        records += record(2, pack("<HH3sH", 1, 2, bytes(3), 7))
    else:
        records = number(0, 0, -2.5) + cell(0x204, 0, 1, b"\x03\0old") + number(1, 2, 7)
    return workbook(records, version)


def compound(stream, fragmented=False):
    """A directory, a single FAT sector and eight ordinary data sectors."""
    assert len(stream) <= 4096
    header = bytearray(512)
    header[:8] = bytes.fromhex("d0cf11e0a1b11ae1")
    pack_into("<5H", header, 24, 62, 3, 0xFFFE, 9, 6)
    pack_into("<8i", header, 44, 1, 0, 0, 4096, -2, 0, -2, 0)
    pack_into("<109i", header, 76, 1, *([-1] * 108))
    directory = bytearray(512)
    for i, name, kind, child, sid, size in [(0, "Root Entry", 5, 1, -2, 0), (128, "Workbook", 2, -1, 2, 4096)]:
        raw = name.encode("utf-16-le")
        directory[i : i + len(raw)] = raw
        pack_into("<HBBiii", directory, i + 64, len(raw) + 2, kind, 1, -1, -1, child)
        pack_into("<ii", directory, i + 116, sid, size)
    fat = [-2, -3] + [-1] * 126
    order = [2, 4, 3, 6, 5, 7, 9, 8] if fragmented else list(range(2, 10))
    sectors = [b""] * 8
    stream = stream.ljust(4096, b"\0")
    for i, sector in enumerate(order):
        fat[sector] = order[i + 1] if i < 7 else -2
        sectors[sector - 2] = stream[i * 512 : i * 512 + 512]
    return bytes(header + directory) + pack("<128i", *fat) + b"".join(sectors)


def formula(row, col, result):
    return cell(6, row, col, result + bytes(8))


def text_formula(row, col, text, count=None, between=b""):
    """A formula with a text result, which follows in a STRING record."""
    raw = text.encode("utf-16-le", "surrogatepass")
    count = len(raw) // 2 if count is None else count
    return formula(row, col, bytes(6) + b"\xff\xff") + between + record(0x207, pack("<HB", count, 1) + raw)


def unusual():
    dimensions = record(0x200, pack("<IIHHH", 0, 999999999, 0, 255, 0))
    rk = cell(0x27E, 0, 0, pack("<i", (-123 << 2) | 3))
    multiple = record(0xBD, pack("<HHHiHIH", 0, 1, 0, 22, 0, 0x40040000, 2))
    text = cell(0x204, 0, 3, b"\x02\0\0\xe9d")
    rich = cell(0xD6, 0, 4, b"\x01\0\0a" + pack("<3H", 1, 0, 7))
    cells = dimensions + rk + multiple + text + rich
    for i, extra in enumerate([b"", record(0x4BC, bytes(10)), record(0x221, bytes(14))]):
        cells += formula(1, i, bytes(6) + b"\xff\xff") + extra + record(0x207, b"\x02\0\0ok")
    cells += cell(0x201, 2, 1) + record(0xBE, pack("<5H", 2, 3, 1, 2, 4))
    cells += cell(0x205, 3, 0, b"\x07\x01") + cell(0x205, 3, 1, b"\x01\0\0")
    cells += formula(3, 2, pack("<d", -0.0))
    for i in range(1, 4):
        cells += formula(4, i - 1, bytes([i, 0, 1, 0, 0, 0, 255, 255]))
    return workbook(cells)


def continued():
    first = pack("<IIHBHI", 3, 2, 4, 12, 2, 5) + b"A\xe9"
    second = b"\x01" + "日本".encode("utf-16-le") + pack("<HH", 0, 1)
    third = pack("<HH", 2, 3) + b"ab"
    fourth = b"cde" + pack("<HB", 2, 1) + "🚲".encode("utf-16-le")
    return [first, second, third, fourth]


def shared():
    sst = b"".join(record(0x3C if i else 0xFC, data) for i, data in enumerate(continued()))
    cells = b"".join(cell(0xFD, 0, i, pack("<i", index)) for i, index in enumerate([0, 1, 0]))
    return workbook(cells, globals_=sst)


def written(rows=10, cols=8):
    book = xlwt.Workbook()
    date = xlwt.easyxf(num_format_str="YYYY-MM-DD")
    sheet = book.add_sheet("Δ")
    for row in range(rows):
        for col in range(cols):
            values = [row, row + 0.123456, "test\r\né", True, "日本", -row, None, xlwt.Formula("1+2")]
            sheet.write(row, col, values[col % len(values)])
    other = book.add_sheet("dates")
    other.write(0, 0, datetime(2020, 2, 29), date)
    other.write_merge(1, 2, 0, 2, "Leap day")
    output = BytesIO()
    book.save(output)
    return output.getvalue()
