"""Compare node graphs and encoding with the original on generated inputs."""

import random

import pytest

import oxiport_pylatexenc as port


def shape(value, states):
    name = type(value).__name__
    if name == "ParsingState":
        key = states.setdefault(id(value), len(states))
        return name, key, value.s, value.in_math_mode, value.math_mode_delimiter, value._fields
    if name == "LatexContextDb":
        return name, value.categories()
    if isinstance(value, (list, tuple)):
        return name, tuple(shape(item, states) for item in value)
    if hasattr(value, "__dict__"):
        return name, tuple((key, shape(item, states)) for key, item in vars(value).items())
    return name, value


def outcome(module, source, pos, tolerant):
    walker = module.latexwalker.LatexWalker(source, tolerant_parsing=tolerant)
    try:
        nodes = walker.get_latex_nodes(pos)
    except Exception as error:
        return type(error).__name__, str(error)
    return shape(nodes, {})


@pytest.mark.parametrize("seed", [1, 27, 304])
def test_random_nodes(original, seed):
    rng = random.Random(seed)
    fragments = [
        "a",
        " \n\n",
        "\x1c",
        "é",
        "😀",
        r"\textbf{x}",
        r"\αβ¹",
        r"\$",
        "% x\r \n ",
        "% x\r\n",
        r"\item[one [two] {three[}]",
        r"$a$$b$",
        r"\(x\)",
        r"\verb+x[]+",
        r"\begin{a*._- ²} y\end{a*._- ²}",
        r"\begin{verbatim} \textbf{ \end{verbatim}",
        "~~--",
        r"\noSuchCommand",
    ]
    for _ in range(120):
        source = "".join(rng.choices(fragments, k=rng.randrange(9)))
        if source and rng.random() < 0.3:
            i = rng.randrange(len(source))
            source = source[:i] + rng.choice(["{", "}", "\\", "", "\ud800", "%"]) + source[i:]
        pos = rng.randrange(len(source) + 1) if rng.random() < 0.3 else 0
        tolerant = rng.choice([True, False])
        assert outcome(port, source, pos, tolerant) == outcome(original, source, pos, tolerant)


@pytest.mark.parametrize("only", [False, True])
def test_random_encode(original, only):
    rng = random.Random(532)
    chars = "a&#%$\x7f \\_\n\te\u0301éÀø–αβ∞"
    for protection in ("braces", "none", "braces-all", "braces-almost-all", "braces-after-macro"):
        options = dict(non_ascii_only=only, replacement_latex_protection=protection)
        left = port.latexencode.UnicodeToLatexEncoder(**options)
        right = original.latexencode.UnicodeToLatexEncoder(**options)
        for _ in range(30):
            source = "".join(rng.choices(chars, k=rng.randrange(200)))
            assert left.unicode_to_latex(source) == right.unicode_to_latex(source)
