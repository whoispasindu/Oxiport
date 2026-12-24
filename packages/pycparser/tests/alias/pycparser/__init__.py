"""Stands for the original in the programs that the original tests start."""

import importlib
import sys

for _name in ("", ".ast_transforms", ".c_ast", ".c_generator", ".c_lexer", ".c_parser"):
    sys.modules[f"pycparser{_name}"] = importlib.import_module(f"oxiport_pycparser{_name}")
