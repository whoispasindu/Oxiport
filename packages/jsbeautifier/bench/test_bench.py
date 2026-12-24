"""Benchmarks of the port against the original on the same input."""

from __future__ import annotations

import subprocess
import sys

import pytest

import oxiport_jsbeautifier

original = pytest.importorskip("jsbeautifier")

PART = """// Part {0}
function handle{0}(request, options) {{
    var result = {{ id: {0}, tags: ['a', "b"], total: 0 }};
    for (var i = 0; i < request.items.length; i++) {{
        if (request.items[i].price > 0 && !options.skip) {{ result.total += request.items[i].price * 1.2; }}
        else {{ continue; }}
    }}
    /* A block comment
     * on two lines. */
    return options.format ? format(result, /[a-z]+/g) : result;
}}
"""
SCRIPT = "".join(PART.format(number) for number in range(20))
MINIFIED = "".join(line.strip() for line in SCRIPT.splitlines() if not line.strip().startswith(("//", "/*", "*")))
CASES = {
    "expression": ("var a=1,b=function(c){return c?[c,2]:{d:'e'}};", {}),
    "function": (PART.format(1), {}),
    "script": (SCRIPT, {}),
    "large_script": (SCRIPT * 10, {}),
    "minified": (MINIFIED, {}),
    "wrapped": (MINIFIED, {"wrap_line_length": 60, "brace_style": "expand"}),
    "templating": ("var a = '{{ b }}';\n{% if c %}\nd({{ e }});\n{% endif %}\n" * 50, {"templating": "django"}),
    "e4x": ('var a = <div class="b"><span>{c}</span></div>;\n' * 100, {"e4x": True}),
    "comments": ("/**\n * Says what follows.\n *\n * @param a {number}\n */\n// more\n" * 100, {}),
}


@pytest.mark.parametrize("name", CASES)
@pytest.mark.parametrize("library", [original, oxiport_jsbeautifier], ids=["original", "oxiport"])
def test_beautify(benchmark, library, name):
    source, values = CASES[name]
    options = library.default_options()
    for key, value in values.items():
        setattr(options, key, value)
    benchmark.group = name
    assert benchmark(library.beautify, source, options) == original.beautify(source, _copy(values))


def _copy(values):
    options = original.default_options()
    for key, value in values.items():
        setattr(options, key, value)
    return options


@pytest.mark.parametrize("module", ["jsbeautifier", "oxiport_jsbeautifier"])
def test_import(benchmark, module):
    benchmark.group = "import"
    benchmark.pedantic(subprocess.run, ([sys.executable, "-c", f"import {module}"],), {"check": True}, rounds=10)


@pytest.mark.parametrize("library", [original, oxiport_jsbeautifier], ids=["original", "oxiport"])
def test_own_beautifier(benchmark, library):
    benchmark.group = "own_beautifier"
    benchmark(lambda: library.Beautifier(library.default_options()).beautify(SCRIPT))
