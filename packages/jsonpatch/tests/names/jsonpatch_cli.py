"""The name `jsonpatch_cli` for the programs that the original tests start."""

import sys

from oxiport_jsonpatch import cli

sys.modules["jsonpatch_cli"] = cli
