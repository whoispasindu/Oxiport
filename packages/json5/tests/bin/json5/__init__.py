"""Stands in for `json5` when an upstream test runs `python -m json5`, and runs the port."""

import sys

import oxiport_json5

sys.modules["json5"] = oxiport_json5
