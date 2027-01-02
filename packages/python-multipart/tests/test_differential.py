"""Compare complete observable behavior and exceptions with python-multipart."""

import random

import pytest

import oxiport_python_multipart as port


def _error_shape(exc):
    if exc is None:
        return None
    return (
        type(exc).__name__,
        str(exc),
        getattr(exc, "offset", None),
        _error_shape(exc.__cause__),
        _error_shape(exc.__context__),
        exc.__suppress_context__,
    )


def _run_options(module, value):
    try:
        ctype, opts = module.multipart.parse_options_header(value)
    except Exception as exc:
        return ("err", _error_shape(exc))
    return ("ok", ctype, list(opts.items()))


def _run_querystring(module, chunks, strict):
    events = []
    callbacks = {
        "on_field_start": lambda: events.append(("start", b"")),
        "on_field_name": lambda d, s, e: events.append(("name", d[s:e])),
        "on_field_data": lambda d, s, e: events.append(("data", d[s:e])),
        "on_field_end": lambda: events.append(("end", b"")),
        "on_end": lambda: events.append(("all_end", b"")),
    }
    parser = module.QuerystringParser(callbacks, strict_parsing=strict)
    written = []
    try:
        for chunk in chunks:
            written.append(parser.write(chunk))
        parser.finalize()
    except Exception as exc:
        return ("err", _error_shape(exc), events, written, int(parser.state), parser._found_sep, parser._current_size)
    return ("ok", events, written, int(parser.state), parser._found_sep, parser._current_size)


def _run_multipart(module, boundary, chunks, max_header_count=8, max_header_size=4224):
    events = []
    callbacks = {
        "on_part_begin": lambda: events.append(("part_begin", b"")),
        "on_header_begin": lambda: events.append(("header_begin", b"")),
        "on_header_field": lambda d, s, e: events.append(("header_field", d[s:e])),
        "on_header_value": lambda d, s, e: events.append(("header_value", d[s:e])),
        "on_header_end": lambda: events.append(("header_end", b"")),
        "on_headers_finished": lambda: events.append(("headers_finished", b"")),
        "on_part_data": lambda d, s, e: events.append(("part_data", d[s:e])),
        "on_part_end": lambda: events.append(("part_end", b"")),
        "on_end": lambda: events.append(("end", b"")),
    }
    parser = module.MultipartParser(
        boundary,
        callbacks,
        max_header_count=max_header_count,
        max_header_size=max_header_size,
    )
    written = []
    try:
        for chunk in chunks:
            written.append(parser.write(chunk))
        parser.finalize()
    except Exception as exc:
        return (
            "err",
            _error_shape(exc),
            events,
            written,
            int(parser.state),
            parser.index,
            parser.flags,
            parser._current_header_count,
            parser._current_header_size,
            dict(parser.marks),
        )
    return (
        "ok",
        events,
        written,
        int(parser.state),
        parser.index,
        parser.flags,
        parser._current_header_count,
        parser._current_header_size,
        dict(parser.marks),
    )


def _run_form(module, content_type, boundary, chunks, config=None):
    items = []
    ended = []

    def on_field(field):
        same_cache = len(field._value) == 1 and field._value[0] is field._cache
        items.append(("field", field.field_name, field.value, field.content_type, list(field._value), same_cache))

    def on_file(file_obj):
        file_obj.file_object.seek(0)
        data = file_obj.file_object.read()
        file_obj.close()
        items.append(("file", file_obj.field_name, file_obj.file_name, file_obj.content_type, data))

    parser = module.FormParser(
        content_type,
        on_field,
        on_file,
        lambda: ended.append(True),
        boundary=boundary,
        config=config or {},
    )
    written = []
    try:
        for chunk in chunks:
            written.append(parser.write(chunk))
        parser.finalize()
    except Exception as exc:
        return (
            "err",
            _error_shape(exc),
            items,
            ended,
            written,
            parser.bytes_received,
            parser.parser._current_size,
            int(parser.parser.state),
        )
    return (
        "ok",
        items,
        ended,
        written,
        parser.bytes_received,
        parser.parser._current_size,
        int(parser.parser.state),
    )


def _random_chunks(rng, data):
    if not data or rng.randrange(3) == 0:
        return [data]
    chunks = []
    pos = 0
    while pos < len(data):
        step = rng.randint(1, max(1, min(16, len(data) - pos)))
        chunks.append(data[pos : pos + step])
        pos += step
    return chunks


@pytest.mark.parametrize("seed", [3, 19, 101])
def test_random_options_header(seed, original):
    rng = random.Random(seed)
    alphabet = list('aAbB01; ="\\:\t*cC/') + ["\xe0"]
    for _ in range(120):
        raw = "".join(rng.choices(alphabet, k=rng.randrange(40)))
        for val in (raw, raw.encode("latin-1")):
            assert _run_options(port, val) == _run_options(original, val)


@pytest.mark.parametrize(
    "value",
    [
        None,
        "",
        b"",
        "   \t  ",
        "a = B; FOO; x=1; x=2",
        'form-data; filename="C:\\a\\b\\c.txt"; filename*="ignore"',
        'form-data; filename="\\\\host\\share\\file.bin"',
        'form-data; a="\\\\\\""; b="x;y"',
        'text/plain"a;b"',
        "a = B; c",
    ],
)
def test_edge_options_header(value, original):
    assert _run_options(port, value) == _run_options(original, value)


@pytest.mark.parametrize("seed", [5, 29])
@pytest.mark.parametrize("strict", [False, True])
def test_random_querystring(seed, strict, original):
    rng = random.Random(seed)
    tokens = [b"a", b"foo", b"1", b"&", b"=", b"&&", b";", b"x=y", b""]
    for _ in range(80):
        data = b"".join(rng.choices(tokens, k=rng.randrange(14)))
        chunks = _random_chunks(rng, data)
        assert _run_querystring(port, chunks, strict) == _run_querystring(original, chunks, strict)


@pytest.mark.parametrize("seed", [7, 43])
def test_random_multipart(seed, original):
    rng = random.Random(seed)
    boundary = b"b"
    pieces = [
        b"preamble\r\n",
        b"\r\n\r\n",
        b"--b\r\n",
        b"--b \t \r\n",
        b'Content-Disposition: form-data; name="a"\r\n',
        b'Content-Disposition: form-data; name="f"; filename="x.bin"\r\n',
        b"Content-Type: text/plain\r\n",
        b"X-Empty:\r\n",
        b"\r\n",
        b"hello",
        b"--bX",
        b"\r\n--b\rX",
        b"\r\n--b-X",
        b"\r\n--b\r",
        b"\r\n--b--\r\n",
        b"epilogue",
    ]
    for _ in range(80):
        body = b"".join(rng.choices(pieces, k=rng.randint(2, 12)))
        chunks = _random_chunks(rng, body)
        assert _run_multipart(port, boundary, chunks) == _run_multipart(original, boundary, chunks)


@pytest.mark.parametrize("seed", [11, 59])
def test_random_form_parser(seed, original):
    rng = random.Random(seed)
    boundary = b"bound"
    for _ in range(50):
        parts = []
        for idx in range(rng.randrange(5)):
            name = f"f{idx}".encode()
            if rng.randrange(2):
                body = rng.choice([b"", b"val", b"--boundX", b"a\r\n--bound\rfoo", b"line1\r\nline2"])
                hdr = b'Content-Disposition: form-data; name="' + name + b'"\r\n'
                if rng.randrange(3) == 0:
                    hdr += b"Content-Type: text/plain\r\n"
                if rng.randrange(5) == 0:
                    hdr += b"Content-Transfer-Encoding: 8BIT\r\n"
                parts.append(b"--" + boundary + b"\r\n" + hdr + b"\r\n" + body)
            else:
                body = rng.choice([b"", b"filedata", b"--bound-x"])
                hdr = b'Content-Disposition: form-data; name="' + name + b'"; filename="n.txt"\r\n'
                hdr += b"Content-Type: application/octet-stream\r\n"
                parts.append(b"--" + boundary + b"\r\n" + hdr + b"\r\n" + body)
        full = b"\r\n".join(parts) + (b"\r\n" if parts else b"") + b"--" + boundary + b"--\r\n"
        if rng.randrange(3) == 0:
            full = b"preamble\r\n" + full
        cfg = {
            "MAX_FIELDS": rng.choice([float("inf"), 1, 2, 10]),
            "MAX_FIELD_SIZE": rng.choice([float("inf"), 5, 50]),
            "MAX_BODY_SIZE": rng.choice([float("inf"), max(1, len(full) // 2), len(full)]),
        }
        chunks = _random_chunks(rng, full)
        assert _run_form(port, "multipart/form-data", boundary, chunks, cfg) == _run_form(
            original, "multipart/form-data", boundary, chunks, cfg
        )

    for _ in range(50):
        qdata = b"&".join(rng.choice([b"a=1", b"b=", b"c", b"=2", b"", b"d=x=y"]) for _ in range(rng.randrange(8)))
        cfg = {
            "MAX_FIELDS": rng.choice([float("inf"), 1, 3, 10]),
            "MAX_FIELD_SIZE": rng.choice([float("inf"), 2, 20]),
        }
        chunks = _random_chunks(rng, qdata)
        assert _run_form(port, "application/x-www-form-urlencoded", None, chunks, cfg) == _run_form(
            original, "application/x-www-form-urlencoded", None, chunks, cfg
        )


def test_callback_exceptions_match_original(original):
    body = (
        b"--b\r\n"
        b'Content-Disposition: form-data; name="a"\r\n\r\nhello\r\n'
        b'--b\r\nContent-Disposition: form-data; name="c"\r\n\r\nworld\r\n'
        b"--b--\r\n"
    )
    for fail_on in ("on_part_begin", "on_header_field", "on_part_data", "on_part_end", "on_end"):

        def run(module, fail_on=fail_on):
            log = []
            callbacks = {
                "on_part_begin": lambda: log.append("part_begin"),
                "on_header_field": lambda d, s, e: log.append(("hf", d[s:e])),
                "on_part_data": lambda d, s, e: log.append(("pd", d[s:e])),
                "on_part_end": lambda: log.append("part_end"),
                "on_end": lambda: log.append("end"),
            }

            def explode(*args):
                raise RuntimeError("boom")

            callbacks[fail_on] = explode
            parser = module.MultipartParser(b"b", callbacks)
            try:
                parser.write(body)
            except Exception as exc:
                return (_error_shape(exc), log, int(parser.state), parser.index, parser.flags, dict(parser.marks))
            return ("ok", log)

        assert run(port) == run(original)
