"""Expected wire bytes and Python state for the native paths."""

from http import HTTPStatus

import pytest

import oxiport_h11 as h11
from oxiport_h11 import _fast, _headers, _state, _writers


def test_versions():
    assert h11.__version__ == "0.16.0"
    assert h11.__oxiport_version__ == "0.1.0"


def test_headers():
    raw = [
        ("X-Test", b"\xff"),
        [b"CONTENT-LENGTH", "03, 03"],
        ("content-Length", b"03"),
        ("Transfer-Encoding", "Chunked"),
    ]
    headers = _fast.library.normalize(raw, False)
    assert headers._full_items == [
        (b"X-Test", b"x-test", b"\xff"),
        (b"CONTENT-LENGTH", b"content-length", b"03"),
        (b"Transfer-Encoding", b"transfer-encoding", b"chunked"),
    ]
    assert h11.Response(status_code=200, headers=headers).headers is headers


def test_constructors():
    headers = (("Host", "example.org"),)
    obj = object.__new__(h11.Request)
    assert _fast.library.request(obj, "GET", headers, "/", "1.1", False)
    assert (obj.method, obj.target, obj.http_version) == (b"GET", b"/", b"1.1")
    assert list(obj.headers) == [(b"host", b"example.org")]
    info = object.__new__(h11.InformationalResponse)
    assert _fast.library.response(info, [], 103, b"1.1", "Early", False)
    assert (info.status_code, info.reason, list(info.headers)) == (103, b"Early", [])


def test_pipeline_and_identity():
    conn = h11.Connection(h11.SERVER)
    buf = conn._receive_buffer
    data = buf._data
    states = conn._cstate.states
    pending = conn._cstate.pending_switch_proposals
    conn.receive_data(b"GET /a HTTP/1.1\nHost: one\nX: \t\xff\t\n\nGET /b HTTP/1.1\r\nHost: two\r\n\r\n")
    request = _fast.library.next_event(conn)
    assert type(request) is h11.Request
    assert request.headers.raw_items() == [(b"Host", b"one"), (b"X", b"\xff")]
    assert conn._request_method is request.method
    assert conn.their_http_version is request.http_version
    assert conn._cstate.states is states
    assert states == {h11.CLIENT: h11.SEND_BODY, h11.SERVER: h11.SEND_RESPONSE}
    assert buf._data is data
    assert (buf._next_line_search, buf._multiple_lines_search) == (0, 0)
    assert _fast.library.next_event(conn) == h11.EndOfMessage()
    assert _fast.library.next_event(conn) is h11.PAUSED
    response = h11.Response(status_code=200, headers=[("X", "1")])
    assert _fast.library.send(conn, response) == b"HTTP/1.1 200 \r\nX: 1\r\nTransfer-Encoding: chunked\r\n\r\n"
    assert conn._cstate.pending_switch_proposals is not pending
    assert response.headers.raw_items() == [(b"X", b"1")]
    assert _fast.library.send(conn, h11.Data(data=b"")) == b""
    assert _fast.library.send(conn, h11.Data(data=bytearray(b"x" * 10))) == b"a\r\nxxxxxxxxxx\r\n"
    assert _fast.library.send(conn, h11.EndOfMessage()) == b"0\r\n\r\n"
    conn.start_next_cycle()
    assert conn.next_event().target == b"/b"


def test_continue_and_length():
    c = h11.Connection(h11.CLIENT)
    headers = [("Expect", "100-Continue"), ("Host", "x"), ("Content-Length", "3")]
    request = h11.Request(method="POST", target="/", headers=headers)
    assert _fast.library.send(c, request) == (
        b"POST / HTTP/1.1\r\nHost: x\r\nExpect: 100-Continue\r\nContent-Length: 3\r\n\r\n"
    )
    assert c.client_is_waiting_for_100_continue
    c.receive_data(b"HTTP/1.1 100\r\n\r\n")
    assert _fast.library.next_event(c) == h11.InformationalResponse(status_code=100, headers=[])
    assert not c.client_is_waiting_for_100_continue
    too_long = h11.Data(data=b"1234")
    assert _fast.library.send(c, too_long) is None
    assert c._writer._length == 3
    assert c.our_state is h11.SEND_BODY
    payload = bytes(range(3))
    assert _fast.library.send(c, h11.Data(data=payload)) is payload
    assert _fast.library.send(c, h11.EndOfMessage()) == b""


def test_split_chunk_and_trailer():
    c = h11.Connection(h11.SERVER)
    c.receive_data(b"POST / HTTP/1.1\r\nHost: x\r\nTransfer-Encoding: chunked\r\n\r\n3\r")
    assert type(_fast.library.next_event(c)) is h11.Request
    assert _fast.library.next_event(c) is h11.NEED_DATA
    assert c._receive_buffer._next_line_search == 2
    c.receive_data(b"\na")
    first = _fast.library.next_event(c)
    assert type(first.data) is bytearray
    assert (first.data, first.chunk_start, first.chunk_end) == (b"a", True, False)
    c.receive_data(b"bc\r")
    last = _fast.library.next_event(c)
    assert (last.data, last.chunk_start, last.chunk_end) == (b"bc", False, True)
    assert _fast.library.next_event(c) is h11.NEED_DATA
    assert c._reader._bytes_to_discard == b"\n"
    c.receive_data(b"\n0\r\n\r\n")
    assert _fast.library.next_event(c) == h11.EndOfMessage()


def test_invalid_block_is_untouched():
    c = h11.Connection(h11.SERVER)
    raw = b"GET / HTTP/1.1\r\nHost: x\r\nHost: y\r\n\r\n"
    c.receive_data(raw)
    assert _fast.library.next_event(c) is None
    assert c.their_state is h11.IDLE
    assert c.trailing_data == (raw, False)
    with pytest.raises(h11.RemoteProtocolError, match="multiple Host"):
        c.next_event()
    assert c.their_state is h11.ERROR


def test_declines():
    class Name(str):
        pass

    for value in [Name("x"), "\ud800", b"a\nb", bytearray(b"y")]:
        assert _fast.library.normalize([(value, b"1")], False) is None
    for code in [True, HTTPStatus.OK, 99, 1000, 2**100]:
        obj = object.__new__(h11.Response)
        assert _fast.library.response(obj, [], code, b"1.1", b"", False) is None
        assert not hasattr(obj, "headers")
    assert type(h11.Response(status_code=HTTPStatus.OK, headers=[]).status_code) is int
    c = h11.Connection(h11.CLIENT)
    c.extra = True
    assert _fast.library.next_event(c) is None


def test_guards(monkeypatch):
    c = h11.Connection(h11.CLIENT)
    req = h11.Request(method="GET", target="/", headers=[("Host", "x")])
    monkeypatch.setattr(_writers, "write_headers", lambda headers, write: write(b"changed\r\n"))
    assert _fast.library.send(c, req) is None
    assert c.our_state is h11.IDLE
    assert c.send(req) == b"GET / HTTP/1.1\r\nchanged\r\n"
    monkeypatch.setattr(_headers, "validate", lambda *args: None)
    assert _fast.library.normalize([("X", "1")], False) is None


def test_http10_and_empty_poll():
    c = h11.Connection(h11.CLIENT)
    req = h11.Request(method="GET", headers=[("Host", "x")], target="/")
    c.send(req)
    c.send(h11.EndOfMessage())
    assert _fast.library.next_event(c) is h11.NEED_DATA
    c.receive_data(b"HTTP/1.0 200 OK\r\n\r\nhello")
    response = _fast.library.next_event(c)
    assert (response.http_version, response.status_code, response.reason) == (b"1.0", 200, b"OK")
    assert not c._cstate.keep_alive
    assert c.our_state is h11.MUST_CLOSE
    data = _fast.library.next_event(c)
    assert (type(data.data), data.data, data.chunk_start, data.chunk_end) == (bytearray, b"hello", False, False)
    assert _fast.library.next_event(c) is h11.NEED_DATA
    c.receive_data(b"")
    assert _fast.library.next_event(c) is None
    assert c.next_event() == h11.EndOfMessage()


def test_head_response():
    c = h11.Connection(h11.SERVER)
    c.receive_data(b"HEAD / HTTP/1.1\r\nHost: x\r\n\r\n")
    c.next_event()
    c.next_event()
    response = h11.Response(status_code=200, headers=[("Content-Length", "20")])
    assert _fast.library.send(c, response) == b"HTTP/1.1 200 \r\nContent-Length: 20\r\n\r\n"
    assert _fast.library.send(c, h11.Data(data=b"x")) is None
    assert c._writer._length == 0
    assert _fast.library.send(c, h11.EndOfMessage()) == b""


def test_large_body_and_partial_length():
    c = h11.Connection(h11.SERVER)
    c.receive_data(b"POST / HTTP/1.1\r\nHost: x\r\nContent-Length: 90000\r\n\r\n" + b"a" * 70000)
    assert _fast.library.next_event(c).method == b"POST"
    assert _fast.library.next_event(c).data == b"a" * 70000
    assert c._reader._remaining == 20000
    assert _fast.library.next_event(c) is h11.NEED_DATA
    c.receive_data(b"b" * 20000 + b"next")
    assert _fast.library.next_event(c).data == b"b" * 20000
    assert _fast.library.next_event(c) == h11.EndOfMessage()
    assert c.trailing_data == (b"next", False)


def test_buffer_export_declines():
    c = h11.Connection(h11.SERVER)
    raw = b"GET / HTTP/1.1\r\nHost: x\r\n\r\n"
    c.receive_data(raw)
    with memoryview(c._receive_buffer._data):
        assert _fast.library.next_event(c) is None
    assert c.trailing_data == (raw, False)
    assert c.their_state is h11.IDLE
    assert _fast.library.next_event(c).target == b"/"


def test_transition_edit(monkeypatch):
    c = h11.Connection(h11.CLIENT)
    request = h11.Request(method="GET", headers=[("Host", "x")], target="/")
    transitions = _state.EVENT_TRIGGERED_TRANSITIONS[h11.CLIENT][h11.IDLE]
    monkeypatch.setitem(transitions, h11.Request, h11.DONE)
    assert _fast.library.send(c, request) is None
    assert c.our_state is h11.IDLE
    assert c.their_state is h11.IDLE
