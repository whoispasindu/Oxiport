"""
    pygments.lexers.math
    ~~~~~~~~~~~~~~~~~~~~

    Just export lexers that were contained in this module.

    :copyright: Copyright 2006-present by the Pygments team, see AUTHORS.
    :license: BSD, see LICENSE for details.
"""

# ruff: noqa: F401
from oxiport_pygments.lexers.python import NumPyLexer
from oxiport_pygments.lexers.matlab import MatlabLexer, MatlabSessionLexer, \
    OctaveLexer, ScilabLexer
from oxiport_pygments.lexers.julia import JuliaLexer, JuliaConsoleLexer
from oxiport_pygments.lexers.r import RConsoleLexer, SLexer, RdLexer
from oxiport_pygments.lexers.modeling import BugsLexer, JagsLexer, StanLexer
from oxiport_pygments.lexers.idl import IDLLexer
from oxiport_pygments.lexers.algebra import MuPADLexer

__all__ = []
