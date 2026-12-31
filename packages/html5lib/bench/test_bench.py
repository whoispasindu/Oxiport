"""Benchmarks comparing oxiport-html5lib against html5lib 1.1."""

import pytest

import oxiport_html5lib as port


@pytest.fixture(scope="session")
def original():
    return pytest.importorskip("html5lib")


SMALL_PAGE = (
    "<!DOCTYPE html><html><head><title>Small</title></head>"
    "<body><h1>Hello</h1><p>A <b>short</b> page with <a href='/x'>a link</a>.</p></body></html>"
)

ARTICLE_PAGE = (
    "<!DOCTYPE html><html lang='en'><head><meta charset='utf-8'><title>Article</title></head><body><article>"
    + "".join(
        f"<section id='s{i}'><h2>Section {i}</h2>"
        f"<p>Paragraph with <em>emphasis</em>, <strong>bold</strong>, and "
        f"<a href='https://example.com/{i}'>link {i}</a> &amp; entities &mdash; ok.</p>"
        f"<ul><li>Item A {i}</li><li>Item B {i}</li></ul></section>"
        for i in range(110)
    )
    + "</article></body></html>"
)

BIG_TABLE = (
    "<!DOCTYPE html><html><body><table><thead><tr><th>ID</th><th>Name</th><th>Value</th></tr></thead><tbody>"
    + "".join(f"<tr><td>{i}</td><td>Row {i}</td><td>{i * 3.14:.2f}</td></tr>" for i in range(1000))
    + "</tbody></table></body></html>"
)

BROKEN_PAGE = (
    "<div><p><b><i>unclosed <em>nested</b> formatting</i> tags "
    + "".join(f"<p><a href='#{i}'><b>link {i}<div>block</b></a>" for i in range(150))
    + "<table>text in table<tr><td>cell 1<td>cell 2</table>"
)

COMMENT_FRAGMENT = "<p>Looks <b>great</b>! Check <a href='https://example.com'>this &rarr;</a></p>"

BYTES_META = (
    b"<!DOCTYPE html><html><head><!-- "
    + (b"x" * 1500)
    + b" --><meta charset='utf-8'><title>Caf\xc3\xa9</title></head><body>"
    + ("<p>Caf\u00e9 &amp; cr\u00e8me</p>" * 40).encode("utf-8")
    + b"</body></html>"
)


def _cases(module):
    parsed_article = module.parse(ARTICLE_PAGE)
    return {
        "small": lambda: module.parse(SMALL_PAGE),
        "article_25kb": lambda: module.parse(ARTICLE_PAGE),
        "big_table": lambda: module.parse(BIG_TABLE),
        "broken": lambda: module.parse(BROKEN_PAGE),
        "fragment_comment": lambda: module.parseFragment(COMMENT_FRAGMENT),
        "bytes_meta": lambda: module.parse(BYTES_META, useChardet=False),
        "dom": lambda: module.parse(SMALL_PAGE, treebuilder="dom"),
        "serialize": lambda: module.serialize(parsed_article),
    }


@pytest.mark.parametrize("which", ["original", "port"])
@pytest.mark.parametrize(
    "case",
    ["small", "article_25kb", "big_table", "broken", "fragment_comment", "bytes_meta", "dom", "serialize"],
)
def test_bench(benchmark, original, which, case):
    module = port if which == "port" else original
    benchmark(_cases(module)[case])


@pytest.mark.parametrize("which", ["original", "port"])
def test_bench_lxml(benchmark, original, which):
    pytest.importorskip("lxml")
    module = port if which == "port" else original
    benchmark(lambda: module.parse(SMALL_PAGE, treebuilder="lxml"))
