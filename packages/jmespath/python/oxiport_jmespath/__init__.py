from oxiport_jmespath import _fast, parser
from oxiport_jmespath.visitor import Options

__version__ = '1.1.0'
__oxiport_version__ = '0.1.0'


def compile(expression):
    return parser.Parser().parse(expression)


def search(expression, data, options=None):
    return parser.Parser().parse(expression).search(data, options=options)


_fast.remember()
