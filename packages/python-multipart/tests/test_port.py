"""Exercise the native Rust paths and the original Python fallback."""

import pytest

import oxiport_python_multipart as port
from oxiport_python_multipart import _fast, exceptions, multipart

SIMPLE_BODY = (
    b"--bound\r\n"
    b'Content-Disposition: form-data; name="user"\r\n'
    b"\r\n"
    b"alice\r\n"
    b"--bound\r\n"
    b'Content-Disposition: form-data; name="doc"; filename="a.txt"\r\n'
    b"Content-Type: text/plain\r\n"
    b"\r\n"
    b"hello\r\n"
    b"--bound--\r\n"
)


def test_versions_and_module_names():
    assert port.__version__ == "0.0.37"
    assert port.__oxiport_version__ == "0.1.0"
    assert multipart.Field.__module__ == "oxiport_python_multipart.multipart"
    assert multipart.MultipartParser.__module__ == "oxiport_python_multipart.multipart"


def test_options_native_and_fallbacks():
    assert _fast.library.options("") == (b"", {})
    assert _fast.library.options(b"") == (b"", {})
    assert _fast.library.options("  Text/Plain \t") == (b"text/plain", {})
    assert _fast.library.options(b'form-data; name="a\\\\\\"b"; name*=utf-8\'\'x') == (
        b"form-data",
        {b"name": b'a\\"b'},
    )
    assert _fast.library.options(b'form-data; filename="C:\\dir\\file.txt"') == (
        b"form-data",
        {b"filename": b"file.txt"},
    )
    assert _fast.library.options(b'form-data; filename="\\\\srv\\share\\f.txt"') == (
        b"form-data",
        {b"filename": b"\\srv\\share\\f.txt"},
    )
    ctype, opts = _fast.library.options("a = B; FOO; x=1; y=2; x=3")
    assert ctype == b"a=b"
    assert list(opts.items()) == [(b"FOO", b""), (b"x", b"3"), (b"y", b"2")]

    class CustomStr(str):
        pass

    class CustomBytes(bytes):
        pass

    assert _fast.library.options(None) is None
    assert _fast.library.options("form-data; name=voilà; É=Ü") == (
        b"form-data",
        {b"name": b"voil\xe0", b"\xe9": b"\xdc"},
    )
    assert _fast.library.options(b"form-data; name=voil\xe0") == (b"form-data", {b"name": b"voil\xe0"})
    assert _fast.library.options("form-data; name=\u0130") is None
    assert _fast.library.options(CustomStr("text/plain")) is None
    assert _fast.library.options(CustomBytes(b"text/plain")) is None
    assert multipart.parse_options_header(None) == (b"", {})
    assert multipart.parse_options_header(b"form-data; name=voil\xc3\xa0") == (
        b"form-data",
        {b"name": b"voil\xc3\xa0"},
    )


def test_multipart_native_identities_and_large_chunk():
    seen_data_objs = []
    events = []
    callbacks = {
        "on_part_begin": lambda: events.append(("part_begin", b"")),
        "on_header_begin": lambda: events.append(("header_begin", b"")),
        "on_header_field": lambda d, s, e: (seen_data_objs.append(d), events.append(("header_field", d[s:e]))),
        "on_header_value": lambda d, s, e: (seen_data_objs.append(d), events.append(("header_value", d[s:e]))),
        "on_header_end": lambda: events.append(("header_end", b"")),
        "on_headers_finished": lambda: events.append(("headers_finished", b"")),
        "on_part_data": lambda d, s, e: (seen_data_objs.append(d), events.append(("part_data", d[s:e]))),
        "on_part_end": lambda: events.append(("part_end", b"")),
        "on_end": lambda: events.append(("end", b"")),
    }
    parser = port.MultipartParser(b"bound", callbacks)
    assert _fast.library.multipart(parser, SIMPLE_BODY, len(SIMPLE_BODY)) == len(SIMPLE_BODY)
    assert parser.state is multipart.END
    assert parser.marks == {}
    assert all(obj is SIMPLE_BODY for obj in seen_data_objs)
    assert ("part_data", b"alice") in events
    assert ("part_data", b"hello") in events
    assert events[-1] == ("end", b"")

    big_payload = b"A" * 80_000
    big_body = b'--bound\r\nContent-Disposition: form-data; name="big"\r\n\r\n' + big_payload + b"\r\n--bound--\r\n"
    got = []
    big_parser = port.MultipartParser(b"bound", {"on_part_data": lambda d, s, e: got.append(d[s:e])})
    assert _fast.library.multipart(big_parser, big_body, len(big_body)) == len(big_body)
    assert b"".join(got) == big_payload


def test_multipart_lookback_and_partial_identities():
    bufs = []
    parser = port.MultipartParser(b"b", {"on_part_data": lambda d, s, e: bufs.append((d, d[s:e]))})
    part1 = b'--b\r\nContent-Disposition: form-data; name="x"\r\n\r\n--bX\r\n--b'
    part2 = b"Y\r\n--b--\r\n"
    assert _fast.library.multipart(parser, part1, len(part1)) == len(part1)
    assert _fast.library.multipart(parser, part2, len(part2)) == len(part2)
    assert bufs[0][0] is parser.boundary
    assert bufs[0][1] == b"--b"
    assert bufs[2][0] is parser.boundary
    assert bufs[2][1] == b"\r\n--b"
    assert b"".join(chunk for _, chunk in bufs) == b"--bX\r\n--bY"


def test_multipart_callback_exception_preserves_state_and_marks():
    boom = RuntimeError("stop")
    observed_marks = {}

    def on_header_field(d, s, e):
        observed_marks.update(parser.marks)
        raise boom

    parser = port.MultipartParser(b"bound", {"on_header_field": on_header_field})
    with pytest.raises(RuntimeError) as caught:
        parser.write(SIMPLE_BODY)
    assert caught.value is boom
    assert caught.value.__context__ is None
    assert parser.state is multipart.START
    assert parser.index == 0
    assert parser.marks == observed_marks
    assert "header_field" in parser.marks


def test_multipart_decline_cases():
    class SubParser(port.MultipartParser):
        pass

    class SubBytes(bytes):
        pass

    parser = port.MultipartParser(b"bound")
    assert _fast.library.multipart(SubParser(b"bound"), SIMPLE_BODY, len(SIMPLE_BODY)) is None
    assert _fast.library.multipart(parser, SubBytes(SIMPLE_BODY), len(SIMPLE_BODY)) is None
    assert _fast.library.multipart(parser, SIMPLE_BODY, True) is None
    assert _fast.library.multipart(parser, SIMPLE_BODY, -1) is None
    assert _fast.library.multipart(parser, SIMPLE_BODY, len(SIMPLE_BODY) + 1) is None

    bad = b"--bound\r\nBad Header: 1\r\n\r\nx\r\n--bound--\r\n"
    assert _fast.library.multipart(parser, bad, len(bad)) is None
    assert parser.state is multipart.START
    assert parser.marks == {}
    with pytest.raises(exceptions.MultipartParseError) as err:
        parser.write(bad)
    assert err.value.offset == 12


def test_querystring_native_and_decline():
    events = []
    data = b"a=1&b=&c&d=two"
    parser = port.QuerystringParser(
        {
            "on_field_start": lambda: events.append(("start", None)),
            "on_field_name": lambda d, s, e: events.append(("name", (d is data, d[s:e]))),
            "on_field_data": lambda d, s, e: events.append(("data", (d is data, d[s:e]))),
            "on_field_end": lambda: events.append(("end", None)),
        }
    )
    assert _fast.library.querystring(parser, data, len(data)) == len(data)
    assert parser.state is multipart.FIELD_DATA
    assert events == [
        ("start", None),
        ("name", (True, b"a")),
        ("data", (True, b"1")),
        ("end", None),
        ("start", None),
        ("name", (True, b"b")),
        ("end", None),
        ("start", None),
        ("name", (True, b"c")),
        ("end", None),
        ("start", None),
        ("name", (True, b"d")),
        ("data", (True, b"two")),
    ]

    strict = port.QuerystringParser(strict_parsing=True)
    bad = b"a=1&&b=2"
    assert _fast.library.querystring(strict, bad, len(bad)) is None
    assert strict.state is multipart.BEFORE_FIELD
    with pytest.raises(exceptions.QuerystringParseError) as err:
        strict.write(bad)
    assert err.value.offset == 4

    big = b"&".join(f"k{i}={'v' * 40}".encode() for i in range(2000))
    count = 0

    def inc():
        nonlocal count
        count += 1

    big_qs = port.QuerystringParser({"on_field_start": inc})
    assert _fast.library.querystring(big_qs, big, len(big)) == len(big)
    assert count == 2000


def test_form_parser_multipart_and_querystring_native():
    fields = []
    files = []
    ended = []
    form = port.FormParser("multipart/form-data", fields.append, files.append, lambda: ended.append(True), b"bound")
    assert _fast.library.form(form, SIMPLE_BODY) == len(SIMPLE_BODY)
    assert form.bytes_received == len(SIMPLE_BODY)
    assert form.parser._current_size == len(SIMPLE_BODY)
    assert form.parser.state is multipart.END
    assert ended == [True]
    assert len(fields) == 1
    assert list(vars(fields[0])) == ["_name", "_value", "_content_type", "_cache"]
    assert fields[0].field_name == b"user"
    assert fields[0].value == b"alice"
    assert fields[0]._value[0] is fields[0]._cache
    assert len(files) == 1
    assert files[0].file_name == b"a.txt"
    assert files[0].content_type == "text/plain"
    files[0].file_object.seek(0)
    assert files[0].file_object.read() == b"hello"
    files[0].close()

    q_fields = []
    q_ended = []
    q_form = port.FormParser("application/x-www-form-urlencoded", q_fields.append, None, lambda: q_ended.append(True))
    body = b"a=1&empty=&bare&last=ok"
    assert _fast.library.form(q_form, body) == len(body)
    assert [(f.field_name, f.value, f._value, f._cache) for f in q_fields] == [
        (b"a", b"1", [b"1"], b"1"),
        (b"empty", None, [], None),
        (b"bare", None, [], None),
    ]
    assert q_fields[0]._value[0] is q_fields[0]._cache
    q_form.finalize()
    assert [(f.field_name, f.value) for f in q_fields] == [
        (b"a", b"1"),
        (b"empty", None),
        (b"bare", None),
        (b"last", b"ok"),
    ]
    assert q_ended == [True]


def test_form_parser_callback_error_and_decline_cases():
    boom = RuntimeError("callback failed")

    def fail(_field):
        raise boom

    form = port.FormParser("multipart/form-data", fail, None, boundary=b"bound")
    with pytest.raises(RuntimeError) as caught:
        form.write(SIMPLE_BODY)
    assert caught.value is boom
    assert form.bytes_received == len(SIMPLE_BODY)
    assert form.parser._current_size == 0

    incomplete = SIMPLE_BODY[:-4]
    f_inc = port.FormParser("multipart/form-data", None, None, boundary=b"bound")
    assert _fast.library.form(f_inc, incomplete) is None
    assert f_inc.bytes_received == 0

    f_lim = port.FormParser("multipart/form-data", None, None, boundary=b"bound", config={"MAX_FIELDS": 0})
    assert _fast.library.form(f_lim, SIMPLE_BODY) is None
    assert f_lim.bytes_received == 0
    with pytest.raises(exceptions.FormParserError, match="Too many fields"):
        f_lim.write(SIMPLE_BODY)


def test_guards_and_safe_metadata(monkeypatch):
    monkeypatch.setattr("builtins._", 1, raising=False)
    monkeypatch.setattr(multipart.Field, "__doc__", "Changed doc.")
    assert _fast.library.options("text/plain") == (b"text/plain", {})
    assert _fast.library.multipart(port.MultipartParser(b"bound"), SIMPLE_BODY, len(SIMPLE_BODY)) == len(SIMPLE_BODY)

    with monkeypatch.context() as ctx:
        ctx.setattr(multipart, "_parseparam", lambda s: ["text/plain", "k=v"])
        assert _fast.library.options("text/plain; a=b") is None
        assert multipart.parse_options_header("text/plain; a=b") == (b"text/plain", {b"k": b"v"})

    with monkeypatch.context() as ctx:
        ctx.setattr(multipart.BaseParser, "callback", multipart.BaseParser.callback)
        assert _fast.library.multipart(port.MultipartParser(b"bound"), SIMPLE_BODY, len(SIMPLE_BODY)) == len(
            SIMPLE_BODY
        )

    with monkeypatch.context() as ctx:
        called = []

        def custom_callback(self, name, data=None, start=None, end=None):
            called.append(name)

        ctx.setattr(multipart.BaseParser, "callback", custom_callback)
        parser = port.MultipartParser(b"bound")
        assert _fast.library.multipart(parser, SIMPLE_BODY, len(SIMPLE_BODY)) is None
        parser.write(SIMPLE_BODY)
        assert "part_begin" in called

    with monkeypatch.context() as ctx:
        ctx.setattr(multipart.Field, "on_end", lambda self: setattr(self, "_cache", b"custom"))
        out = []
        form = port.FormParser("multipart/form-data", out.append, None, boundary=b"bound")
        assert _fast.library.form(form, SIMPLE_BODY) is None
        form.write(SIMPLE_BODY)
        assert out[0].value == b"custom"


def test_non_ascii_file_name_and_repeated_headers_stay_on_the_whole_body_road(original):
    body = (
        b'--bound\r\nContent-Disposition: form-data; name="old"\r\n'
        b'Content-Disposition: form-data; name="a"; name="f"; filename="r\xc3\xa9sum\xc3\xa9.txt"\r\n\r\n'
        b"text\r\n--bound--\r\n"
    )

    def run(library):
        files = []
        form = library.FormParser("multipart/form-data", None, files.append, boundary="bound")
        return form, files

    form, files = run(multipart)
    assert _fast.library.form(form, body) == len(body)
    reference, expected = run(original.multipart)
    reference.write(body)
    assert [(f.field_name, f.file_name) for f in files] == [(f.field_name, f.file_name) for f in expected]


def test_very_many_events_use_the_original_code():
    data = b"a&" * 400_000
    parser = multipart.QuerystringParser()
    assert _fast.library.querystring(parser, data, len(data)) is None
    assert parser.write(data) == len(data)
