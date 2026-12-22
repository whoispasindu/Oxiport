"""
    pygments.lexers.compiled
    ~~~~~~~~~~~~~~~~~~~~~~~~

    Just export lexer classes previously contained in this module.

    :copyright: Copyright 2006-present by the Pygments team, see AUTHORS.
    :license: BSD, see LICENSE for details.
"""

# ruff: noqa: F401
from oxiport_pygments.lexers.jvm import JavaLexer, ScalaLexer
from oxiport_pygments.lexers.c_cpp import CLexer, CppLexer
from oxiport_pygments.lexers.d import DLexer
from oxiport_pygments.lexers.objective import ObjectiveCLexer, \
    ObjectiveCppLexer, LogosLexer
from oxiport_pygments.lexers.go import GoLexer
from oxiport_pygments.lexers.rust import RustLexer
from oxiport_pygments.lexers.c_like import ECLexer, ValaLexer, CudaLexer
from oxiport_pygments.lexers.pascal import DelphiLexer, PortugolLexer, Modula2Lexer
from oxiport_pygments.lexers.ada import AdaLexer
from oxiport_pygments.lexers.business import CobolLexer, CobolFreeformatLexer
from oxiport_pygments.lexers.fortran import FortranLexer
from oxiport_pygments.lexers.prolog import PrologLexer
from oxiport_pygments.lexers.python import CythonLexer
from oxiport_pygments.lexers.graphics import GLShaderLexer
from oxiport_pygments.lexers.ml import OcamlLexer
from oxiport_pygments.lexers.basic import BlitzBasicLexer, BlitzMaxLexer, MonkeyLexer
from oxiport_pygments.lexers.dylan import DylanLexer, DylanLidLexer, DylanConsoleLexer
from oxiport_pygments.lexers.ooc import OocLexer
from oxiport_pygments.lexers.felix import FelixLexer
from oxiport_pygments.lexers.nimrod import NimrodLexer
from oxiport_pygments.lexers.crystal import CrystalLexer

__all__ = []
