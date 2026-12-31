"""Exercise both Rust roads and their Python fallbacks."""

import pytest

import oxiport_pylatexenc as port
from oxiport_pylatexenc import _fast, latexwalker, macrospec
from oxiport_pylatexenc.latex2text import LatexNodes2Text
from oxiport_pylatexenc.latexencode import RULE_DICT, UnicodeToLatexConversionRule, UnicodeToLatexEncoder


def native(source, *, pos=0, **kwargs):
    walker = latexwalker.LatexWalker(source, **kwargs)
    made = _fast.library.nodes(walker, pos, None)
    assert made is not None
    return made


def test_versions():
    assert port.__version__ == "2.12"
    assert port.__oxiport_version__ == "0.1.0"


def test_nodes_and_fields():
    source = r"Hi \textbf{Ada} $x$."
    nodes, start, length = native(source)
    assert (start, length) == (0, 20)
    assert [node.latex_verbatim() for node in nodes] == ["Hi ", r"\textbf{Ada}", " ", "$x$", "."]
    plain, macro, _, math, _ = nodes
    assert list(vars(plain)) == ["parsing_state", "pos", "len", "_fields", "_redundant_fields", "chars"]
    assert plain._fields is plain._redundant_fields
    assert macro.parsing_state is plain.parsing_state is math.parsing_state
    assert macro.macroname == "textbf"
    assert macro.nodeargd.argspec == "{"
    assert macro.nodeargd.argnlist is macro.nodeargs
    group = macro.nodeargs[0]
    assert group.delimiters == ("{", "}")
    assert group.nodelist[0].chars == "Ada"
    assert group.nodelist[0].parsing_state is plain.parsing_state
    assert math.nodelist[0].parsing_state.math_mode_delimiter == "$"
    assert math.nodelist[0].parsing_state is not math.parsing_state
    assert LatexNodes2Text().latex_to_text(source) == "Hi Ada x."


def test_comment_paragraph_and_character_offsets():
    nodes, pos, length = native("α%β\r\n  X\n\nz ", pos=1)
    assert (pos, length) == (1, 11)
    assert (nodes[0].pos, nodes[0].comment, nodes[0].comment_post_space) == (1, "β", "")
    assert (nodes[1].pos, nodes[1].chars) == (3, "\r\n  X\n\nz ")


def test_verbatim_and_environment_aliases():
    parser = macrospec.MacroStandardArgsParser("[{")
    context = latexwalker.get_default_latex_context_db().filter_context()
    context.add_context_category("test", environments=[macrospec.EnvironmentSpec("example", parser, True)])
    text = r"\begin{example}[opt]{arg}\verb+é+ z\end{example}"
    (node,), _, _ = native(text, latex_context=context)
    assert node.environmentname is node.envname
    assert node.nodeargd.argspec is parser.argspec
    assert node.optargs == [node.nodeargd.argnlist[0]]
    assert node.args is node.nodeargd.legacy_nodeoptarg_nodeargs[1]
    assert node.args is not node.nodeargd.argnlist
    verb, chars = node.nodelist
    assert verb.parsing_state is chars.parsing_state
    assert verb.parsing_state.math_mode_delimiter == "{example}"
    assert verb.nodeargd.verbatim_text == "é"
    assert verb.nodeargd.verbatim_text is verb.nodeargs[0].chars
    assert verb.nodeargd.verbatim_delimiters == ("+", "+")


@pytest.mark.parametrize("source", ["{", "}", r"\begin", r"\end{x}", r"\textbf", "$x", r"\verb!x"])
def test_parse_errors_decline(source):
    walker = latexwalker.LatexWalker(source, tolerant_parsing=False)
    assert _fast.library.nodes(walker, 0, None) is None
    assert walker._failed_args is None
    with pytest.raises(latexwalker.LatexWalkerParseError) as exc:
        walker.get_latex_nodes()
    assert type(exc.value) is latexwalker.LatexWalkerParseError
    assert walker._failed_args is None


def test_subclasses_and_replaced_bindings_decline(monkeypatch):
    class Text(str):
        pass

    class Walker(latexwalker.LatexWalker):
        pass

    assert _fast.library.nodes(Walker("x"), 0, None) is None
    assert _fast.library.nodes(latexwalker.LatexWalker(Text("x")), 0, None) is None
    walker = latexwalker.LatexWalker("x")
    assert _fast.library.nodes(walker, False, None) is None
    assert _fast.library.nodes(walker, 10**100, None) is None
    monkeypatch.setattr(latexwalker.LatexCharsNode, "__init__", lambda self, **kwargs: None)
    assert _fast.library.nodes(walker, 0, None) is None


def test_added_comparison_keeps_rust(monkeypatch):
    monkeypatch.setattr(macrospec.ParsedMacroArgs, "__eq__", lambda self, other: True)
    assert native(r"\textbf{a}")


@pytest.mark.parametrize(
    ("protection", "expected"),
    [
        ("none", r"\foo!"),
        ("braces", r"{\foo}!"),
        ("braces-all", r"{\foo}{!}"),
        ("braces-almost-all", r"{\foo}!"),
        ("braces-after-macro", r"\foo{}!"),
    ],
)
def test_encoding_protection(protection, expected):
    rule = UnicodeToLatexConversionRule(RULE_DICT, {ord("é"): r"\foo", ord("!"): "!"})
    encoder = UnicodeToLatexEncoder(conversion_rules=[rule], replacement_latex_protection=protection)
    assert _fast.library.encode(encoder, "e\u0301!") == expected
    encoder.replacement_latex_protection = "none"
    assert encoder.unicode_to_latex("e\u0301!") == expected


def test_encode_fallback_and_del_boundary():
    encoder = UnicodeToLatexEncoder(non_ascii_only=True)
    assert _fast.library.encode(encoder, "\x00\x7f$") == "\x00\x7f$"
    strict = UnicodeToLatexEncoder(unknown_char_policy="fail", unknown_char_warning=False)
    assert _fast.library.encode(strict, "\ud800") is None
    assert _fast.library.encode(strict, "🦄") is None
    with pytest.raises(ValueError, match=r"U\+1F984") as exc:
        strict.unicode_to_latex("🦄")
    assert exc.value.__context__ is None
