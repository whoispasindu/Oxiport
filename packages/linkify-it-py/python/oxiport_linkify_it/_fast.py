"""Connects the Python code to the Rust code, and builds patterns only once.

Everything that `library` has gives nothing when the original code has to do the work.
"""

import re

from . import ucre
from ._guard import is_same

# How many filled patterns are kept.
_KEPT = 64


class _Nothing:
    """Stands for the Rust code where it can not be used."""

    def __getattr__(self, name):
        return lambda *arguments: None


library = _Nothing()
__oxiport_version__ = None

_ucre = dict(ucre.__dict__)
_built = {}
_filled = {}


def build_re(build, opts):
    """`ucre.build_re`, which is run once for each value of `---`."""
    if build is ucre.build_re and type(opts) is dict and ucre.__dict__ == _ucre:
        dash = opts.get("---")
        if dash is None or type(dash) is bool:
            dash = bool(dash)
            if dash not in _built:
                _built[dash] = build(opts)
            return _built[dash].copy()
    return build(opts)


def fill(template, tlds):
    """`template.replace("%TLDS%", tlds)`, which is run once for the same texts."""
    if type(template) is not str or type(tlds) is not str:
        return template.replace("%TLDS%", tlds)
    key = (template, tlds)
    found = _filled.get(key)
    if found is None:
        if len(_filled) >= _KEPT:
            _filled.clear()
        found = _filled[key] = template.replace("%TLDS%", tlds)
    return found


def _templates(opts):
    """The patterns that the Rust code compares with."""
    made = ucre.build_re(opts)
    made["http"] = "\\/\\/" + made["src_auth"] + made["src_host_port_strict"] + made["src_path"]
    made["not_http"] = (
        made["src_auth"]
        + "(?:localhost|(?:(?:"
        + made["src_domain"]
        + ")\\.)+"
        + made["src_domain_root"]
        + ")"
        + made["src_port"]
        + made["src_host_terminator"]
        + made["src_path"]
    )
    made["mailto"] = made["src_email_name"] + "@" + made["src_host_strict"]
    return made


def start(main):
    """Get ready, when the library is loaded completely. `main` is the module `main`."""
    global library, __oxiport_version__
    try:
        from . import _core
    except ImportError as error:
        if "subinterpreter" not in str(error):
            raise
        return
    __oxiport_version__ = _core.__version__
    if not _core.is_home():
        return

    def method(self):
        pass

    types = (
        type(library.__getattr__),
        type(method),
        main.LinkifyIt._create_normalizer(None).__code__,
        re.Pattern,
    )
    templates = [_templates({}), _templates({"---": True})]
    library = _core.Library(vars(main), vars(re), templates, types, is_same, object.__new__)
