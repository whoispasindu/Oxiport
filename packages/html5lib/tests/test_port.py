"""Exercise the Rust HTML5 parser, lazy wrappers, and Python fallback paths."""

import io
import xml.etree.ElementTree as ET

import pytest

import oxiport_html5lib as port
from oxiport_html5lib import _fast, constants, html5parser

NS = "{http://www.w3.org/1999/xhtml}"


def _prepare_parser(text, **parser_kwargs):
    parser = port.HTMLParser(**parser_kwargs)
    parser.innerHTMLMode = False
    parser.container = None
    parser.scripting = False
    parser.tokenizer = html5parser._tokenizer.HTMLTokenizer(text, parser=parser)
    parser.reset()
    return parser


def test_versions_and_basic_parse():
    assert port.__version__ == "1.1"
    assert port.__oxiport_version__ == "0.1.0"
    doc = port.parse("<p>Hello <b>world</b>")
    assert doc.tag == f"{NS}html"
    body = doc.find(f"{NS}body")
    p = body.find(f"{NS}p")
    assert p.text == "Hello "
    assert p[0].tag == f"{NS}b"
    assert p[0].text == "world"


def test_native_path_taken():
    parser = _prepare_parser("<!DOCTYPE html><p>ok</p>")
    assert _fast.library.parse(parser) is True
    assert "_later" in parser.tree.__dict__
    doc = parser.tree.getDocument()
    assert "_later" in parser.tree.__dict__
    assert doc.find(f"{NS}body/{NS}p").text == "ok"


def test_errors_and_compat_modes():
    p_no = port.HTMLParser()
    p_no.parse("<!DOCTYPE html><html><head><title>x</title></head><body><p>a</p></body></html>")
    assert p_no.compatMode == "no quirks"
    assert p_no.errors == []

    p_quirks = port.HTMLParser()
    p_quirks.parse("<p>missing doctype<b>")
    assert p_quirks.compatMode == "quirks"
    assert p_quirks.errors[0] == ((1, 3), "expected-doctype-but-got-start-tag", {"name": "p"})
    assert p_quirks.errors[-1][1] == "expected-closing-tag-but-got-eof"

    p_limited = port.HTMLParser()
    p_limited.parse(
        '<!DOCTYPE HTML PUBLIC "-//W3C//DTD HTML 4.01 Transitional//EN" '
        '"http://www.w3.org/TR/html4/loose.dtd"><p>ok</p>'
    )
    assert p_limited.compatMode == "limited quirks"


def test_encoding_and_late_meta_reparse():
    base = "<title>Caf\u00e9</title><!--a--><meta charset='utf-8'>".encode()
    pad = 10240 - len(base) + 1
    data = base.replace(b"-a-", b"-" + (b"a" * pad) + b"-")
    parser = port.HTMLParser(namespaceHTMLElements=False)
    doc = parser.parse(data, useChardet=False)
    assert parser.documentEncoding == "utf-8"
    assert doc.find(".//title").text == "Caf\u00e9"

    ct = (
        b"<!DOCTYPE html><head>"
        + (b" " * 1500)
        + b'<meta http-equiv="Content-Type" content="text/html; charset=utf-8">'
    )
    ct += "<p>na\u00efve</p>".encode()
    p2 = port.HTMLParser(namespaceHTMLElements=False)
    doc2 = p2.parse(ct, useChardet=False)
    assert p2.documentEncoding == "utf-8"
    assert doc2.find(".//p").text == "na\u00efve"


def test_file_objects_and_chunk_boundaries():
    payload = "<!DOCTYPE html><p>" + ("a" * 12000) + "\r\n" + ("b" * 12000) + "</p>"
    doc_s = port.parse(io.StringIO(payload), namespaceHTMLElements=False)
    doc_b = port.parse(io.BytesIO(payload.encode("utf-8")), namespaceHTMLElements=False)
    assert doc_s.find(".//p").text == ("a" * 12000) + "\n" + ("b" * 12000)
    assert doc_b.find(".//p").text == doc_s.find(".//p").text


@pytest.mark.parametrize(
    "container,html,expected_tags",
    [
        ("div", "<p>one</p><b>two</b>", ["p", "b"]),
        ("table", "<tr><td>cell</td></tr>", ["tbody"]),
        ("tbody", "<tr><td>cell</td></tr>", ["tr"]),
        ("tr", "<td>a</td><th>b</th>", ["td", "th"]),
        ("select", "<option>1</option><optgroup label='g'><option>2</option></optgroup>", ["option", "optgroup"]),
        ("title", "<b>not a tag</b>", []),
        ("textarea", "<p>raw</p>", []),
        ("style", "a > b { color: red; }", []),
        ("script", "if (a < b) {}", []),
        ("plaintext", "<b>literal", []),
        ("frameset", "<frame src='a'><noframes>hi</noframes>", ["frame", "noframes"]),
    ],
)
def test_parse_fragment_containers(container, html, expected_tags):
    frag = port.parseFragment(html, container=container, namespaceHTMLElements=False)
    assert frag.tag == "DOCUMENT_FRAGMENT"
    assert [child.tag for child in frag] == expected_tags


def test_later_materialization_and_wrapper_structure():
    tb_cls = port.getTreeBuilder("etree", fullTree=True)
    parser = port.HTMLParser(tree=tb_cls, namespaceHTMLElements=False)
    doc_el = parser.parse("<!DOCTYPE html><!-- hi --><html><head></head><body><form><b>x")
    assert "_later" in parser.tree.__dict__
    with pytest.raises(AttributeError):
        _ = parser.tree.does_not_exist
    assert "_later" in parser.tree.__dict__

    doc_wrapper = parser.tree.document
    assert "_later" not in parser.tree.__dict__
    assert doc_wrapper._element is doc_el
    assert list(vars(doc_wrapper)) == [
        "_name",
        "_namespace",
        "_element",
        "nameTuple",
        "parent",
        "_childNodes",
        "_flags",
    ]
    doctype_w, comment_w, html_w = doc_wrapper._childNodes
    assert doctype_w.name == "<!DOCTYPE>"
    assert doctype_w.parent is doc_wrapper
    assert list(vars(comment_w)) == ["_element", "parent", "_childNodes", "_flags"]
    assert comment_w.data == " hi "
    assert html_w.parent is doc_wrapper
    assert parser.tree.headPointer.name == "head"
    assert parser.tree.formPointer.name == "form"
    assert [el.name for el in parser.tree.openElements] == ["html", "body", "form", "b"]
    assert [el.name for el in parser.tree.activeFormattingElements] == ["b"]

    parser.tree.reset()
    assert "_later" not in parser.tree.__dict__
    assert parser.tree.openElements == []


def test_later_fragment_wrappers_and_reset():
    parser = port.HTMLParser(namespaceHTMLElements=False)
    frag = parser.parseFragment("<b><i>hi")
    assert "_later" in parser.tree.__dict__
    assert frag.tag == "DOCUMENT_FRAGMENT"
    assert frag.text == ""
    assert frag[0].tag == "b"
    assert [el.name for el in parser.tree.openElements] == ["html", "b", "i"]
    assert parser.tree.openElements[0]._childNodes == []
    assert parser.tree.openElements[1].parent._element is frag


def test_deep_nesting():
    depth = 3000
    html = "<!DOCTYPE html>" + ("<div>" * depth) + "leaf" + ("</div>" * depth)
    doc = port.parse(html, namespaceHTMLElements=False)
    node = doc.find("body")
    for _ in range(depth):
        node = node[0]
        assert node.tag == "div"
    assert node.text == "leaf"


def test_namespace_false_and_full_tree():
    tb_full = port.getTreeBuilder("etree", fullTree=True)
    doc = port.HTMLParser(tree=tb_full, namespaceHTMLElements=False).parse("<!DOCTYPE html><p>a</p>")
    assert doc.tag == "DOCUMENT_ROOT"
    assert doc[0].tag == "<!DOCTYPE>"
    assert doc[1].tag == "html"


def test_strict_mode_valid_and_error():
    p_ok = port.HTMLParser(strict=True, namespaceHTMLElements=False)
    doc = p_ok.parse("<!DOCTYPE html><html><head></head><body><p>ok</p></body></html>")
    assert doc.find("body/p").text == "ok"

    p_err = port.HTMLParser(strict=True)
    with pytest.raises(html5parser.ParseError) as exc_info:
        p_err.parse("<p>no doctype</p>")
    assert exc_info.value.__context__ is None
    assert "Expected DOCTYPE" in str(exc_info.value)


def test_declines_and_guards(monkeypatch):
    class CustomParser(port.HTMLParser):
        pass

    cp = CustomParser()
    cp.innerHTMLMode = False
    cp.container = None
    cp.scripting = False
    cp.tokenizer = html5parser._tokenizer.HTMLTokenizer("<p>x</p>", parser=cp)
    cp.reset()
    assert _fast.library.parse(cp) is None

    assert port.parse("<p>\ud800</p>", namespaceHTMLElements=False).find("body/p").text == "\ud800"

    p_debug = port.HTMLParser(debug=True)
    p_debug.parse("<p>a</p>")
    assert len(p_debug.log) > 0

    dom = port.parse("<p>hi</p>", treebuilder="dom")
    assert dom.documentElement.tagName == "html"

    p_reuse = port.HTMLParser(namespaceHTMLElements=False)
    d1 = p_reuse.parse("<!DOCTYPE html><pre>")
    d2 = p_reuse.parse("<!DOCTYPE html><pre>\nhello</pre>")
    assert d1.find("body/pre").text is None
    assert d2.find("body/pre").text == "hello"

    monkeypatch.setattr(constants, "E", dict(constants.E))
    p_patched = _prepare_parser("<!DOCTYPE html><p>a</p>")
    assert _fast.library.parse(p_patched) is None

    monkeypatch.undo()
    orig_el = ET.Element
    monkeypatch.setattr(ET, "Element", lambda tag, attrib=None: orig_el(tag, attrib or {}))
    p_et = _prepare_parser("<!DOCTYPE html><p>a</p>")
    assert _fast.library.parse(p_et) is None
