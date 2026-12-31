"""Run the same workloads for each library with pytest-benchmark."""

import pytest

import oxiport_h11

GET = (
    b"GET /catalog?sort=price HTTP/1.1\r\nHost: shop.example\r\nAccept: text/html,*/*\r\n"
    b"User-Agent: Example/1.0\r\nAccept-Encoding: gzip, deflate, br\r\nAccept-Language: en-US,en\r\n"
    b"Connection: keep-alive\r\nCookie: id=42\r\nCache-Control: no-cache\r\nPragma: no-cache\r\n"
    b"Sec-Fetch-Mode: navigate\r\nSec-Fetch-Site: same-origin\r\nUpgrade-Insecure-Requests: 1\r\n\r\n"
)
API = [("Host", "api.example"), ("Accept", "application/json"), ("X-Key", "1"), ("X-Id", "2"), ("User-Agent", "app")]
RESPONSE = b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok"
POST = b"POST / HTTP/1.1\r\nHost: x\r\nContent-Length: 102400\r\n\r\n"
BODY = b"a" * 102400
PIECES = tuple(BODY[i : i + 16384] for i in range(0, len(BODY), 16384))
HEADERS = [(f"X-Header-{i}", f"value-{i}") for i in range(8)]
CHUNKS = b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n" + b"4\r\ndata\r\n" * 50 + b"0\r\n\r\n"


@pytest.fixture(params=["h11", "oxiport_h11"])
def lib(request):
    if request.param == "h11":
        return pytest.importorskip("h11")
    return oxiport_h11


def server(lib):
    c = lib.Connection(lib.SERVER)
    c.receive_data(GET)
    c.next_event()
    c.next_event()
    return c


def client(lib):
    c = lib.Connection(lib.CLIENT)
    c.send(lib.Request(method="GET", target="/", headers=API))
    c.send(lib.EndOfMessage())
    return c


def test_server(benchmark, lib):
    def run():
        c = server(lib)
        c.send(lib.Response(status_code=200, headers=[("Content-Length", "2")]))
        c.send(lib.Data(data=b"ok"))
        c.send(lib.EndOfMessage())
        c.start_next_cycle()

    benchmark(run)


def test_client(benchmark, lib):
    def run():
        c = client(lib)
        c.receive_data(RESPONSE)
        c.next_event()
        c.next_event()
        c.next_event()
        c.start_next_cycle()

    benchmark(run)


def test_post(benchmark, lib):
    def run():
        c = lib.Connection(lib.SERVER)
        c.receive_data(POST)
        c.next_event()
        for piece in PIECES:
            c.receive_data(piece)
            c.next_event()
        c.next_event()

    benchmark(run)


def test_chunked_send(benchmark, lib):
    def run():
        c = server(lib)
        c.send(lib.Response(status_code=200, headers=[]))
        for _ in range(50):
            c.send(lib.Data(data=b"data"))
        c.send(lib.EndOfMessage())

    benchmark(run)


def test_chunked_receive(benchmark, lib):
    def run():
        c = client(lib)
        c.receive_data(CHUNKS)
        for _ in range(52):
            c.next_event()

    benchmark(run)


def test_response(benchmark, lib):
    benchmark(lib.Response, status_code=200, headers=HEADERS)


def test_api_request(benchmark, lib):
    benchmark(lib.Request, method="GET", target="/items", headers=API)


def test_three_parts(benchmark, lib):
    parts = (GET[:30], GET[30:100], GET[100:])

    def run():
        c = lib.Connection(lib.SERVER)
        for part in parts:
            c.receive_data(part)
            c.next_event()
        c.next_event()

    benchmark(run)


def test_invalid(benchmark, lib):
    def run():
        c = lib.Connection(lib.SERVER)
        c.receive_data(b"GET / HTTP/1.1\r\n\r\n")
        try:
            c.next_event()
        except lib.RemoteProtocolError:
            return
        raise AssertionError("Missing Host accepted")

    benchmark(run)
