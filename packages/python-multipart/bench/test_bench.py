"""Benchmarks comparing oxiport-python-multipart against python-multipart."""

import string

import pytest

import oxiport_python_multipart as port

BOUNDARY = b"------------------------WqclBHaXe8KIsoSum4zfZ6"
CHUNK_SIZE = 64 * 1024
PRINTABLE = string.printable.encode("ascii")


@pytest.fixture(scope="session")
def original():
    return pytest.importorskip("python_multipart")


def _pattern(pat, size):
    return (pat * (size // len(pat) + 1))[:size]


def _part(name, body, filename=None):
    disp = b'form-data; name="' + name + b'"'
    if filename is not None:
        disp += b'; filename="' + filename + b'"'
    headers = b"Content-Disposition: " + disp + b"\r\n"
    if filename is not None:
        headers += b"Content-Type: application/octet-stream\r\n"
    return b"--" + BOUNDARY + b"\r\n" + headers + b"\r\n" + body


def _form(parts):
    return b"\r\n".join(parts) + b"\r\n--" + BOUNDARY + b"--\r\n"


def _chunks(data, size):
    return [data[i : i + size] for i in range(0, len(data), size)]


LOGIN_FORM = _form([_part(b"email", b"alice@example.com"), _part(b"password", b"s3cr3t-password!")])
FORM_30 = _form([_part(f"field_{i}".encode(), _pattern(PRINTABLE, 48 + i)) for i in range(30)])
FORM_30_100B = _chunks(FORM_30, 100)
URLENCODED_30 = b"&".join(f"field_{i}={'v' * 48}".encode() for i in range(30))
UPLOAD_8MB = _chunks(_form([_part(b"file", _pattern(PRINTABLE, 8 * 1024 * 1024), filename=b"upload.bin")]), CHUNK_SIZE)
CRLF_1MB = _chunks(_form([_part(b"file", _pattern(b"\r\n", 1024 * 1024), filename=b"crlf.bin")]), CHUNK_SIZE)
OPTION_HEADERS = [
    b'form-data; name="avatar"; filename="photo.jpg"',
    b'multipart/form-data; boundary="----WebKitFormBoundary7MA4YWxkTrZu0gW"',
    'form-data; name="note"; filename="C:\\Users\\demo\\report \\"final\\".pdf"',
    "application/x-www-form-urlencoded; charset=utf-8",
]


def _run_form(module, content_type, boundary, chunks):
    fields = []
    files = []
    parser = module.FormParser(content_type, fields.append, files.append, boundary=boundary)
    for chunk in chunks:
        parser.write(chunk)
    parser.finalize()
    return len(fields) + len(files)


def _run_starlette_multipart(module, chunks):
    items = []
    cur_field = bytearray()
    cur_value = bytearray()
    cur_data = bytearray()
    headers = []

    def on_part_begin():
        headers.clear()
        cur_data.clear()

    def on_header_field(data, start, end):
        cur_field.extend(data[start:end])

    def on_header_value(data, start, end):
        cur_value.extend(data[start:end])

    def on_header_end():
        headers.append((bytes(cur_field).lower(), bytes(cur_value)))
        cur_field.clear()
        cur_value.clear()

    def on_part_data(data, start, end):
        cur_data.extend(data[start:end])

    def on_part_end():
        items.append((list(headers), bytes(cur_data)))

    parser = module.MultipartParser(
        BOUNDARY,
        {
            "on_part_begin": on_part_begin,
            "on_header_field": on_header_field,
            "on_header_value": on_header_value,
            "on_header_end": on_header_end,
            "on_part_data": on_part_data,
            "on_part_end": on_part_end,
        },
    )
    for chunk in chunks:
        parser.write(chunk)
    parser.finalize()
    return len(items)


def _run_querystring_parser(module, data):
    items = []
    name = bytearray()
    value = bytearray()

    def on_field_name(d, s, e):
        name.extend(d[s:e])

    def on_field_data(d, s, e):
        value.extend(d[s:e])

    def on_field_end():
        items.append((bytes(name), bytes(value)))
        name.clear()
        value.clear()

    parser = module.QuerystringParser(
        {
            "on_field_name": on_field_name,
            "on_field_data": on_field_data,
            "on_field_end": on_field_end,
        }
    )
    parser.write(data)
    parser.finalize()
    return len(items)


def _run_stream_upload(module, chunks):
    total = 0

    def on_part_data(_data, start, end):
        nonlocal total
        total += end - start

    parser = module.MultipartParser(BOUNDARY, {"on_part_data": on_part_data})
    for chunk in chunks:
        parser.write(chunk)
    parser.finalize()
    return total


def _run_options(module):
    parse = module.multipart.parse_options_header
    out = 0
    for _ in range(50):
        for header in OPTION_HEADERS:
            out += len(parse(header)[1])
    return out


def _cases(module):
    return {
        "login_form": lambda: _run_form(module, "multipart/form-data", BOUNDARY, [LOGIN_FORM]),
        "form_30_fields": lambda: _run_form(module, "multipart/form-data", BOUNDARY, [FORM_30]),
        "multipart_30_starlette": lambda: _run_starlette_multipart(module, [FORM_30]),
        "urlencoded_30_form": lambda: _run_form(module, "application/x-www-form-urlencoded", None, [URLENCODED_30]),
        "urlencoded_30_parser": lambda: _run_querystring_parser(module, URLENCODED_30),
        "upload_8mb_64k": lambda: _run_stream_upload(module, UPLOAD_8MB),
        "crlf_1mb": lambda: _run_stream_upload(module, CRLF_1MB),
        "form_100b_chunks": lambda: _run_form(module, "multipart/form-data", BOUNDARY, FORM_30_100B),
        "parse_options_header": lambda: _run_options(module),
    }


@pytest.mark.parametrize("which", ["original", "port"])
@pytest.mark.parametrize(
    "case",
    [
        "login_form",
        "form_30_fields",
        "multipart_30_starlette",
        "urlencoded_30_form",
        "urlencoded_30_parser",
        "upload_8mb_64k",
        "crlf_1mb",
        "form_100b_chunks",
        "parse_options_header",
    ],
)
def test_bench(benchmark, original, which, case):
    module = port if which == "port" else original
    benchmark(_cases(module)[case])
