"""The name `jsonpatch` for the programs that the original tests start."""

import sys

import oxiport_jsonpatch

sys.modules["jsonpatch"] = oxiport_jsonpatch
