"""Random code and options, compared with the original."""

from __future__ import annotations

import random
import time
from typing import Any

import oxiport_jsbeautifier as port

PIECES = (  # noqa: SIM905
    "var |let |if|else |for|while|do |switch|case |default|return |function |async |await |import |from |class |new "
    "|in |of |get |set |try|catch|a|b|foo|(|)|[|]|{|}|;|,|.|...|?.|?|:|::|=|==|=>|+|-|++|--|*|/|<|>|!|&&| | |\t|\n|\n\n"
    "|\r\n|'|\"|`|${|\\|\\x41|\\u0041|1|0x1f|.5|\u0663|\u00e9|\U0001f600|<!--|-->|#!|#include |#1=|/re/g|<a>|</a>|<{x}>"
    "|{{|}}|{%|%}|{#|#}|<?php |?>|<%|%>|/* beautify ignore:start */|/* beautify ignore:end */"
    "|/* beautify preserve:start */|/* beautify preserve:end */|/**\n * d\n */|// c\n|/*|*/"
).split("|")

CHOICES: dict[str, list[Any]] = {
    "brace_style": ["collapse", "expand", "end-expand", "none", "expand,preserve-inline", "preserve-inline"],
    "wrap_line_length": [1, 10, 40],
    "indent_size": [0, 2, 8],
    "indent_with_tabs": [True],
    "indent_level": [2],
    "indent_empty_lines": [True],
    "templating": [["django"], ["erb", "php"], ["handlebars"], ["django", "handlebars", "php", "erb"]],
    "e4x": [True],
    "jslint_happy": [True],
    "operator_position": ["before-newline", "after-newline", "preserve-newline"],
    "keep_array_indentation": [True],
    "preserve_newlines": [False],
    "max_preserve_newlines": [1, 2],
    "end_with_newline": [True],
    "eol": ["\r\n", "xx"],
    "comma_first": [True],
    "unindent_chained_methods": [True],
    "break_chained_methods": [True],
    "space_in_paren": [True],
    "space_in_empty_paren": [True],
    "space_after_anon_function": [True],
    "space_after_named_function": [True],
    "space_before_conditional": [False],
    "unescape_strings": [True],
}


def outcome(library: Any, source: str, values: dict[str, Any]) -> Any:
    options = library.default_options()
    for name, value in values.items():
        setattr(options, name, value)
    try:
        return library.beautify(source, options)
    except Exception as error:
        return type(error).__name__, str(error)


def test_random_code(original: Any):
    random_numbers = random.Random(1)
    end = time.monotonic() + 15
    for _ in range(12000):
        length = random_numbers.randrange(1, random_numbers.choice([6, 25, 100]))
        source = "".join(random_numbers.choice(PIECES) + random_numbers.choice(["", " "]) for _ in range(length))
        values = {
            name: random_numbers.choice(found) for name, found in CHOICES.items() if random_numbers.random() < 0.1
        }
        assert outcome(port, source, values) == outcome(original, source, values), (source, values)
        if time.monotonic() > end:
            break
