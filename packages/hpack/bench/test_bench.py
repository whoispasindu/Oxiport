"""Benchmarks for HPACK encoding, decoding, and Huffman coding."""

import pytest

import oxiport_hpack as port

BROWSER_REQUEST = [
    (":method", "GET"),
    (":scheme", "https"),
    (":authority", "www.example.com"),
    (":path", "/api/v2/items?page=1&limit=50&sort=updated"),
    ("user-agent", "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 Chrome/131.0.0.0 Safari/537.36"),
    ("accept", "text/html,application/xhtml+xml,application/xml;q=0.9,image/avif,image/webp,*/*;q=0.8"),
    ("accept-language", "en-US,en;q=0.9"),
    ("accept-encoding", "gzip, deflate, br"),
    ("cache-control", "no-cache"),
    ("sec-fetch-dest", "document"),
    ("sec-fetch-mode", "navigate"),
    ("sec-fetch-site", "none"),
    ("upgrade-insecure-requests", "1"),
]

RESPONSE_COOKIES = [
    (":status", "200"),
    ("content-type", "application/json; charset=utf-8"),
    ("cache-control", "private, max-age=0, no-cache"),
    ("server", "nginx/1.27.3"),
    ("date", "Wed, 30 Dec 2026 00:00:00 GMT"),
    ("strict-transport-security", "max-age=31536000; includeSubDomains; preload"),
    (
        "set-cookie",
        "session_id=" + "a1b2c3d4e5f6g7h8" * 16 + "; Path=/; HttpOnly; Secure; SameSite=Lax",
    ),
    (
        "set-cookie",
        "prefs=" + "theme=dark&lang=en&tz=UTC&" * 12 + "; Path=/; Max-Age=2592000; Secure",
    ),
    (
        "set-cookie",
        "csrf_token=" + "9z8y7x6w5v4u3t2s" * 16 + "; Path=/; Secure; SameSite=Strict",
    ),
]

HUFFMAN_1KB = (
    b"GET /api/v2/search?q=http2+hpack+compression&page=1 HTTP/2.0; "
    b"cookie=session_0123456789abcdef; accept=application/json\r\n"
) * 9
HUFFMAN_1KB = HUFFMAN_1KB[:1024]


@pytest.fixture(scope="session")
def original():
    return pytest.importorskip("hpack")


def calls(module):
    cold_block = module.Encoder().encode(BROWSER_REQUEST)

    warm_encoder = module.Encoder()
    warm_encoder.encode(BROWSER_REQUEST)
    warm_block = warm_encoder.encode(BROWSER_REQUEST)

    warm_decoder = module.Decoder()
    warm_decoder.decode(cold_block)

    response_block = module.Encoder().encode(RESPONSE_COOKIES)

    coder = module.huffman.HuffmanEncoder(
        module.huffman_constants.REQUEST_CODES,
        module.huffman_constants.REQUEST_CODES_LENGTH,
    )
    huffman_encoded = coder.encode(HUFFMAN_1KB)

    return {
        "encode_cold": lambda: module.Encoder().encode(BROWSER_REQUEST),
        "encode_warm": lambda: warm_encoder.encode(BROWSER_REQUEST),
        "encode_warm_generator": lambda: warm_encoder.encode(header for header in BROWSER_REQUEST),
        "decode_cold": lambda: module.Decoder().decode(cold_block),
        "decode_warm": lambda: warm_decoder.decode(warm_block),
        "response_cookies_encode": lambda: module.Encoder().encode(RESPONSE_COOKIES),
        "response_cookies_decode": lambda: module.Decoder().decode(response_block),
        "huffman_encode_1k": lambda: coder.encode(HUFFMAN_1KB),
        "huffman_decode_1k": lambda: module.huffman_table.decode_huffman(huffman_encoded),
    }


@pytest.mark.parametrize("which", ["original", "port"])
@pytest.mark.parametrize(
    "op",
    [
        "encode_cold",
        "encode_warm",
        "encode_warm_generator",
        "decode_cold",
        "decode_warm",
        "response_cookies_encode",
        "response_cookies_decode",
        "huffman_encode_1k",
        "huffman_decode_1k",
    ],
)
def test_bench(benchmark, original, which, op):
    module = port if which == "port" else original
    benchmark(calls(module)[op])
