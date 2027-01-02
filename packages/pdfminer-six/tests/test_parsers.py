"""Compare parser state at the boundaries visible to callers."""

import io
from types import MethodType

import pytest
from test_differential import exception

import oxiport_pdfminer as port
from oxiport_pdfminer import _fast, _parser, pdfparser, psparser


def make(module, name, data):
    if name == "PDFStreamParser":
        return module.pdfparser.PDFStreamParser(data)
    if name == "PDFContentParser":
        return module.pdfinterp.PDFContentParser([module.pdftypes.PDFStream({}, data)])
    if name == "CMapParser":
        return module.cmapdb.CMapParser(module.cmapdb.FileUnicodeMap(), io.BytesIO(data))
    if name == "Type1FontHeaderParser":
        return module.pdffont.Type1FontHeaderParser(io.BytesIO(data))
    if name == "PDFParser":
        return module.pdfparser.PDFParser(io.BytesIO(data))
    return module.psparser.PSStackParser(io.BytesIO(data))


def state(obj, kept, seen):
    name = type(obj).__name__
    if isinstance(obj, float):
        return name, obj.hex()
    if obj is None or isinstance(obj, (int, str, bytes)):
        return name, obj
    index, _ = kept.setdefault(id(obj), (len(kept), obj))
    if index in seen:
        return index
    seen.add(index)

    def visit(value):
        return state(value, kept, seen)

    if isinstance(obj, (list, tuple)):
        value = tuple(map(visit, obj))
    elif isinstance(obj, set):
        value = sorted(obj)
    elif isinstance(obj, io.BytesIO):
        value = obj.tell(), obj.getvalue()
    elif isinstance(obj, MethodType):
        value = obj.__name__, visit(obj.__self__)
    else:
        d = obj if isinstance(obj, dict) else vars(obj)
        value = tuple((visit(k), visit(v)) for k, v in d.items())
    return name, index, value


def trace(module, name, data, actions):
    parser = make(module, name, data)
    kept = {}
    for method, args in actions:
        failure = None
        try:
            result = getattr(parser, method)(*args)
        except Exception as err:
            failure = exception(err)
            result = None
        if isinstance(result, tuple):
            pos, token = result
            if isinstance(token, module.psparser.PSKeyword):
                assert module.psparser.KWD(token.name) is token
            if isinstance(token, module.psparser.PSLiteral):
                assert module.psparser.LIT(token.name) is token
        yield failure, state((parser, result, args), kept, set())


PARSERS = ["PSStackParser", "PDFParser", "PDFStreamParser", "PDFContentParser", "CMapParser", "Type1FontHeaderParser"]


@pytest.mark.parametrize("name", PARSERS)
def test_interleaved(original, name):
    data = b"[ 1 --5 +5 .5 4.-3 1. (x\\101) <f 12> true ] << /B#41 3 >>\r\n%test\nfalse endobj "
    actions = [(k, ()) for k in ("nextobject", "nexttoken", "nextline")] + [("seek", (2,))] + [("nextobject", ())] * 13
    assert list(trace(original, name, data, actions)) == list(trace(port, name, data, actions))


@pytest.mark.parametrize("size", [1, 4, 4096])
def test_edges(original, size, monkeypatch):
    for module in (original, port):
        monkeypatch.setattr(module.psparser.PSBaseParser, "BUFSIZ", size)
    token = b"[(hello\\012) /xy <10>] "
    actions = [("nextobject", ()), ("nexttoken", ())]
    for i in range(len(token)):
        data = b" " * (size - i) + token
        assert list(trace(original, "PDFStreamParser", data, actions)) == list(
            trace(port, "PDFStreamParser", data, actions)
        )


def test_instance_override():
    parser = pdfparser.PDFStreamParser(b"1 2")
    parser.fillbuf()
    parser.nexttoken = lambda: (9, 8)
    assert parser.nextobject() == (9, 8)


def test_class_override(monkeypatch):
    parser = pdfparser.PDFStreamParser(b"1 2")
    parser.fillbuf()
    monkeypatch.setattr(psparser.PSStackParser, "push", lambda self, pair: self.curstack.append((3, 4)))
    assert parser.nextobject() == (3, 4)


def test_parser_answer():
    parser = pdfparser.PDFStreamParser(b"[/One 2 (three) true] ")
    parser.fillbuf()
    assert _parser.objects(parser) is True
    assert parser.results == [(0, [psparser.LIT("One"), 2, b"three", True])]
    assert _fast.guard.ready()


def interpret(module, blocks):
    observations = []

    class Device(module.pdfdevice.PDFDevice):
        def paint_path(self, *args):
            observations.append((interpreter.argstack, interpreter.curpath, args))

    class Interpreter(module.pdfinterp.PDFPageInterpreter):
        def do_Tj(self, text):
            observations.append((self.argstack, tuple(self.argstack), self.textstate, text))

        def do_TJ(self, items):
            observations.append((self.argstack, tuple(self.argstack), self.graphicstate, items))

    manager = module.pdfinterp.PDFResourceManager()
    interpreter = Interpreter(manager, Device(manager))
    streams = []
    for i, data in enumerate(blocks):
        stream = module.pdftypes.PDFStream({}, data)
        stream.set_objid(i + 1, 0)
        streams.append(stream)
    failure = None
    try:
        interpreter.render_contents({}, streams)
    except Exception as err:
        failure = exception(err)
    return failure, state((interpreter, streams, observations), {}, set())


@pytest.mark.parametrize(
    "streams",
    [
        [b"q 10 2 3 m 35 4 l S BT 1 2 Td (hi) Tj [(abc) -4 (d)] TJ ET Q"],
        [b"1 2 3 cm q 4 5 re f* .5 g 8 unknown Q"],
        [b"q 1 0 0 1 2 5 cm BI /W 1 /H 1 ID x EI Q"],
        [b"BT 1 0 0 1 30 32 Tm (X) Tj", b"23 (Y) Tj ET"],
    ],
)
def test_interpreter(original, streams):
    assert interpret(original, streams) == interpret(port, streams)


def test_position_and_stack_identity():
    parser = pdfparser.PDFStreamParser(b" " * 300 + b"(two) /NewName ")
    parser.fillbuf()
    old = parser.curstack
    tokens = parser._tokens
    results = parser.results
    before = parser._parse1
    pair = parser.nextobject()
    assert old[0] is pair and old is not parser.curstack
    assert pair[0] is parser._curtokenpos
    assert pair[1] is parser._curtoken
    assert parser._parse1 == before and parser._parse1 is not before
    assert parser.results is results and parser._tokens is tokens
    assert parser.nextobject()[1] is psparser.LIT("NewName")


def test_parser_subclass():
    class Special(pdfparser.PDFStreamParser):
        def push(self, *pairs):
            super().push(*((i, str(item)) for i, item in pairs))

    parser = Special(b"1 2 3 ")
    assert [parser.nextobject() for _ in range(3)] == [(0, "1"), (2, "2"), (4, "3")]


def test_changed_escapes(monkeypatch):
    parser = pdfparser.PDFStreamParser(b"(\\n\\n) ")
    parser.fillbuf()
    monkeypatch.setitem(psparser.ESC_STRING, b"n", 65)
    assert parser.nextobject() == (0, b"AA")


def test_changed_keyword_table(monkeypatch):
    parser = pdfparser.PDFStreamParser(b"[ 1 ] ")
    parser.fillbuf()
    token = psparser.KWD(b"replacement")
    monkeypatch.setitem(psparser.PSKeywordTable.dict, b"[", token)
    assert parser.nextobject() == (0, token)


def test_patched_nexttoken(monkeypatch):
    parser = pdfparser.PDFStreamParser(b"1 2 ")
    parser.fillbuf()
    monkeypatch.setattr(psparser.PSBaseParser, "nexttoken", lambda self: (3, 44))
    assert parser.nextobject() == (3, 44)


def test_unclosed_string_and_bad_escape(original):
    actions = [("nextobject", ()), ("nextobject", ()), ("nexttoken", ()), ("nextline", ())]
    for data in (b"1 (xy\\771)", b"1 (\\\r\n", b"1 % test\r\n(unclosed", b"1 [<< /A >>]"):
        assert list(trace(original, "PDFStreamParser", data, actions)) == list(
            trace(port, "PDFStreamParser", data, actions)
        )
