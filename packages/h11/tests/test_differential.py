"""Compare complete traces with the separately installed h11 release."""

import random

import pytest

import oxiport_h11 as port


def snapshot(c):
    reader = c._reader
    return (
        repr(c.our_state),
        repr(c.their_state),
        c._request_method,
        c.their_http_version,
        c.client_is_waiting_for_100_continue,
        c._cstate.keep_alive,
        c.trailing_data,
        c._receive_buffer._next_line_search,
        c._receive_buffer._multiple_lines_search,
        getattr(reader, "_remaining", None),
        getattr(reader, "_bytes_in_chunk", None),
        getattr(reader, "_bytes_to_discard", None),
        getattr(reader, "_reading_trailer", None),
    )


def trace(lib, request, parts):
    c = lib.Connection(lib.SERVER if request else lib.CLIENT)
    if not request:
        c.send(lib.Request(method="GET", target="/", headers=[("Host", "x")]))
        c.send(lib.EndOfMessage())
    results = []
    for part in parts:
        c.receive_data(part)
        while True:
            try:
                event = c.next_event()
            except lib.RemoteProtocolError as exc:
                results.append((str(exc), exc.error_status_hint, snapshot(c)))
                return results
            headers = event.headers.raw_items() if hasattr(event, "headers") else None
            results.append((repr(event), headers, snapshot(c)))
            if event is lib.NEED_DATA or event is lib.PAUSED or isinstance(event, lib.ConnectionClosed):
                break
    return results


def fragments(rng, wire):
    cuts = sorted(rng.sample(range(1, len(wire)), min(len(wire) - 1, rng.randrange(1, 10))))
    return [wire[a:b] for a, b in zip([0, *cuts], [*cuts, len(wire)])]


@pytest.mark.parametrize("is_request", [True, False])
def test_fragments(original, is_request):
    rng = random.Random(2481)
    for _ in range(150):
        body = rng.randbytes(rng.randint(1, 60))
        line = rng.choice([b"GET /", b"POST /path", b"! /?", b"A /", b"GET \x80"]) + b" HTTP/1.1"
        if not is_request:
            line = rng.choice([b"HTTP/1.1 200 OK", b"HTTP/1.1 204", b"HTTP/1.0 404 \xff", b"HTTP/1.1 099"])
        extra = rng.choice([b"", b"X: \xff\r\n", b"X:\x00\r\n", b"Host: y\r\n", b"X: a\r\n b\r\n"])
        if rng.choice([True, False]):
            wire = b"Transfer-Encoding: Chunked\r\n\r\n%x;foo\r\n" % len(body) + body + b"\r\n0\r\n\r\n"
        else:
            wire = b"Content-Length: %d\r\n\r\n" % len(body) + body
        parts = fragments(rng, line + b"\r\nHost: x\r\n" + extra + wire)
        assert trace(port, is_request, parts) == trace(original, is_request, parts)


def exchange(lib, wire, code, headers):
    c = lib.Connection(lib.SERVER)
    c.receive_data(wire)
    c.next_event()
    c.next_event()
    try:
        event = lib.Response(status_code=code, headers=headers)
        result = c.send(event)
        return result, snapshot(c), type(c._writer).__name__, getattr(c._writer, "_length", None)
    except lib.LocalProtocolError as exc:
        return str(exc), exc.error_status_hint, snapshot(c)


def test_responses(original):
    rng = random.Random(171)
    for _ in range(200):
        method = rng.choice([b"GET", b"POST", b"HEAD"])
        version = rng.choice([b"1.0", b"1.1"])
        wire = method + b" / HTTP/" + version + b"\r\nHost: x\r\n\r\n"
        code = rng.choice([101, 200, 204, 304, 400, 999])
        headers = rng.sample(
            [
                ("Connection", "keep-alive, X"),
                ("Content-Length", "05, 05"),
                ("X", "Y"),
                ("transfer-encoding", "chunked"),
                ("content-length", "6"),
                ("Host", "name"),
                ("Connection", "close"),
            ],
            rng.randrange(6),
        )
        assert exchange(port, wire, code, headers) == exchange(original, wire, code, headers)


def normalize(lib, headers):
    try:
        return lib.Response(status_code=200, headers=headers).headers._full_items
    except (lib.LocalProtocolError, UnicodeError, TypeError) as exc:
        return type(exc).__name__, str(exc), getattr(exc, "error_status_hint", None)


def test_random_headers(original):
    rng = random.Random(188)
    for _ in range(600):
        headers = []
        for _ in range(rng.randrange(1, 6)):
            name = rng.choice([b"X", b"content-length", b"transfer-Encoding", rng.randbytes(3)])
            value = rng.choice([b"", b"CHUNKED", b"003", b"3,3", b"3,4", rng.randbytes(rng.randrange(12))])
            headers.append((name, value))
        assert normalize(port, headers) == normalize(original, headers)
