"""
    pygments.lexers.text
    ~~~~~~~~~~~~~~~~~~~~

    Lexers for non-source code file types.

    :copyright: Copyright 2006-present by the Pygments team, see AUTHORS.
    :license: BSD, see LICENSE for details.
"""

# ruff: noqa: F401
from oxiport_pygments.lexers.configs import ApacheConfLexer, NginxConfLexer, \
    SquidConfLexer, LighttpdConfLexer, IniLexer, RegeditLexer, PropertiesLexer, \
    UnixConfigLexer
from oxiport_pygments.lexers.console import PyPyLogLexer
from oxiport_pygments.lexers.textedit import VimLexer
from oxiport_pygments.lexers.markup import BBCodeLexer, MoinWikiLexer, RstLexer, \
    TexLexer, GroffLexer
from oxiport_pygments.lexers.installers import DebianControlLexer, DebianSourcesLexer, SourcesListLexer
from oxiport_pygments.lexers.make import MakefileLexer, BaseMakefileLexer, CMakeLexer
from oxiport_pygments.lexers.haxe import HxmlLexer
from oxiport_pygments.lexers.sgf import SmartGameFormatLexer
from oxiport_pygments.lexers.diff import DiffLexer, DarcsPatchLexer
from oxiport_pygments.lexers.data import YamlLexer
from oxiport_pygments.lexers.textfmts import IrcLogsLexer, GettextLexer, HttpLexer

__all__ = []
