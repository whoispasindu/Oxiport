"""Tiny uncompressed PDFs with predictable offsets and graphics state."""


def stream(data, attributes=b""):
    return b"<< /Length %d %s >>\nstream\n%s\nendstream" % (len(data), attributes, data)


def pdf(data, *, vertical=False, figure=False, newline=b"\n", depth=0, extra=0):
    resources = b"/Font << /F1 5 0 R >> /XObject << /Fig 6 0 R >>"
    font = b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>"
    if vertical:
        font = (
            b"<< /Type /Font /Subtype /Type0 /BaseFont /Test /Encoding /Identity-V /ToUnicode /Identity-V "
            b"/DescendantFonts [7 0 R] >>"
        )
    if figure:
        data += b"\nq 1 0 0 1 24 64 cm /Fig Do Q"
    objects = [
        b"<< /Type /Catalog /Pages 2 0 R >>",
        b"<< /Type /Pages /Count 1 /Kids [3 0 R] >>",
        b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << " + resources + b" >> /Contents 4 0 R >>",
        stream(data),
        font,
        stream(
            b"BT /F1 10 Tf 12 34 Td (Inner) Tj ET" + (b" /Sub Do" if depth else b""),
            b"/Type /XObject /Subtype /Form /BBox [0 0 120 80] /Matrix [1 0.1 0 1 2 3] "
            b"/Resources << /Font << /F1 5 0 R >> /XObject << /Sub 8 0 R >> >>",
        ),
        b"<< /Type /Font /Subtype /CIDFontType2 /BaseFont /Test "
        b"/CIDSystemInfo << /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> "
        b"/FontDescriptor << /FontName /Test /FontBBox [0 -200 1000 800] >> >>",
        stream(
            b"BT /F1 8 Tf 12 34 Td (Nested) Tj ET",
            b"/Subtype /Form /BBox [0 0 80 40] /Resources << /Font << /F1 5 0 R >> >>",
        ),
    ]
    objects.extend([b"<< /Count 0 >>"] * extra)
    out = bytearray(b"%PDF-1.4" + newline)
    offsets = []
    for n, obj in enumerate(objects, 1):
        offsets.append(len(out))
        out.extend(b"%d 0 obj" % n + newline + obj + newline + b"endobj" + newline)
    start = len(out)
    out.extend(b"xref\n0 %d\n0000000000 65535 f \n" % (len(objects) + 1))
    for offset in offsets:
        out.extend(b"%010d 00000 n \n" % offset)
    out.extend(b"trailer\n<< /Size %d /Root 1 0 R >>\nstartxref\n%d\n%%%%EOF\n" % (len(objects) + 1, start))
    return bytes(out)


def paragraph(rows=1, text=b"Hello world"):
    return pdf(b"BT /F1 11 Tf 30 760 Td 14 TL " + (b"(" + text + b") Tj T* ") * rows + b"ET")
