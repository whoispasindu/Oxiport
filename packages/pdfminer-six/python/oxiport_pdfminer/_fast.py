"""Connect the rendering hooks after each original module finishes loading."""

import logging
import sys
from weakref import WeakKeyDictionary

from ._guard import is_same


class _Nothing:
    def __getattr__(self, name):
        return lambda *args: None


def _load():
    try:
        from . import _core
    except ImportError as error:
        if "subinterpreter" not in str(error):
            raise
    else:
        if _core.is_home():
            return _core
    return _Nothing()


library = _load()
guard = library.Guard(is_same)
modules = {}
classes = {}
_names = {
    "layout": "LAParams IndexAssigner LTItem LTText LTComponent LTChar LTAnno LTContainer LTExpandableContainer "
    "LTTextContainer LTTextLine LTTextLineHorizontal LTTextLineVertical LTTextBox LTTextBoxHorizontal "
    "LTTextBoxVertical LTTextGroup LTTextGroupLRTB LTTextGroupTBRL LTLayoutContainer LTPage LTFigure "
    "Plane INF uniq fsplit apply_matrix_rect heapq",
    "utils": "apply_matrix_pt apply_matrix_rect translate_matrix mult_matrix compatible_encode_method Plane drange",
    "converter": "PDFLayoutAnalyzer PDFPageAggregator PDFConverter TextConverter LTChar LTPage LTFigure LTAnno "
    "LTText LTContainer LTTextBox LTImage utils log mult_matrix",
    "pdfdevice": "PDFDevice PDFTextDevice utils logger",
    "pdffont": "PDFFont PDFSimpleFont PDFType1Font PDFTrueTypeFont PDFType3Font PDFCIDFont safe_float",
    "cmapdb": "CMap CMapBase IdentityCMap IdentityCMapByte FileCMap PyCMap UnicodeMap IdentityUnicodeMap "
    "FileUnicodeMap PyUnicodeMap log nunpack choplist struct",
}


def watch(namespace):
    """Save the original definitions before callers can modify the module."""
    if guard is None:
        return
    name = namespace["__name__"]
    short = name.rsplit(".", 1)[-1]
    modules[short] = sys.modules[name]
    names = _names[short].split()
    guard.watch(namespace, names)
    if short == "layout":
        guard.watch(vars(namespace["heapq"]), ["heappush", "heappop", "heapify"])
    for key in names:
        value = namespace[key]
        if isinstance(value, type) and value.__module__ == name:
            classes[key] = value
            fields = vars(value)
            keys = [k for k, v in fields.items() if isinstance(v, (property, staticmethod, classmethod))]
            guard.watch(fields, [])
            if keys:
                guard.watch(fields, keys)


def analyze(page, chars, params):
    if guard is None or type(page) not in (classes["LTPage"], classes["LTFigure"], classes["LTLayoutContainer"]):
        return None
    if (
        "bbox" not in vars(page)
        or type(params) is not classes["LAParams"]
        or vars(page).keys()
        & {
            "group_objects",
            "group_textlines",
            "group_textboxes",
        }
    ):
        return None
    if sys.getrecursionlimit() < 500:
        return None
    if chars is None:
        chars = vars(page).get("_objs")
        if (
            type(chars) is not list
            or not chars
            or type(chars[0]) is not classes["LTChar"]
            or type(chars[-1]) is not classes["LTChar"]
        ):
            return None
    return library.analyze(guard, modules["layout"], chars, vars(page)["bbox"], params)


_fonts = WeakKeyDictionary()


def _cache(font, info):
    tables = (info[0], info[1], info[2], info[7])
    if any(type(table) is not dict and table is not None and table is not ... for table in tables):
        return None
    if any(type(n) not in (int, float) for n in info[3:7]):
        return None
    key = tuple((id(t), len(t) if type(t) is dict else 0) for t in tables) + info[3:7] + (id(info[8]),)
    entry = _fonts.get(font)
    if entry is None or entry[0] != key:
        entry = _fonts[font] = (key, {})
    return entry[1]


def _font(font, vertical):
    cls = type(font)
    cid = cls is classes["PDFCIDFont"]
    if not cid and cls not in (
        classes["PDFSimpleFont"],
        classes["PDFType1Font"],
        classes["PDFTrueTypeFont"],
        classes["PDFType3Font"],
    ):
        return None
    d = vars(font)
    if d.keys() & {"to_unichr", "decode", "is_vertical", "get_descent", "char_width", "char_disp", "is_multibyte"}:
        return None
    if cid:
        cmap = d.get("cmap")
        if type(cmap) not in (
            classes["CMap"],
            classes["FileCMap"],
            classes["PyCMap"],
            classes["IdentityCMap"],
            classes["IdentityCMapByte"],
        ) or "decode" in vars(cmap):
            return None
        if d.get("vertical") is not vertical:
            return None
    elif vertical:
        return None
    umap = d.get("unicode_map")
    mapping = None
    if umap is not None:
        if type(umap) not in (
            classes["UnicodeMap"],
            classes["IdentityUnicodeMap"],
            classes["FileUnicodeMap"],
            classes["PyUnicodeMap"],
        ) or "get_unichr" in vars(umap):
            return None
        mapping = ... if type(umap) is classes["IdentityUnicodeMap"] else vars(umap).get("cid2unichr")
    if "fontname" not in d or "unicode_map" not in d or (cid and "default_disp" not in d):
        return None
    decoder = font if cid else None
    if cid and type(cmap) in (classes["CMap"], classes["PyCMap"], classes["FileCMap"]):
        decoder = vars(cmap).get("code2cid")
        if type(decoder) is not dict:
            return None
    return _metrics(font, d, mapping, cid, decoder)


def _metrics(font, d, mapping, cid, decoder):
    info = (
        d.get("widths"),
        mapping,
        None if cid else d.get("cid2unicode"),
        d.get("hscale"),
        d.get("default_width"),
        d.get("descent"),
        d.get("vscale"),
        d.get("disps"),
        d.get("default_disp"),
        decoder,
        d["fontname"],
    )
    cache = _cache(font, info)
    if cache is None:
        return None
    return (*info, cache)


def _ordinary(device):
    cls = type(device)
    base = classes["PDFLayoutAnalyzer"]
    if base not in cls.__mro__ or cls.__getattribute__ not in (
        object.__getattribute__,
        classes["TextConverter"].__getattribute__,
    ):
        return False
    if cls.render_char is not base.render_char or cls.handle_undefined_char is not base.handle_undefined_char:
        return False
    return not (
        object.__getattribute__(device, "__dict__").keys()
        & {"render_char", "handle_undefined_char", "receive_layout", "write_text"}
    )


def render(device, vertical, font, args):
    if guard is None or "converter" not in modules or not guard.ready() or not _ordinary(device):
        return None
    info = _font(font, vertical)
    if info is None or modules["cmapdb"].log.isEnabledFor(logging.DEBUG):
        return None
    if type(device) not in (classes["TextConverter"], classes["PDFPageAggregator"]) and any(
        "cur_item" in vars(cls) for cls in type(device).__mro__
    ):
        return None
    page = object.__getattribute__(device, "__dict__").get("cur_item")
    if type(page) not in (classes["LTPage"], classes["LTFigure"], classes["LTLayoutContainer"]) or "add" in vars(page):
        return None
    items = vars(page).get("_objs")
    if type(items) not in (list, _Pending):
        return None
    made = library.render(args, info, vertical)
    if made is None:
        return None
    position, batch = made
    if type(items) is _Pending:
        items.append(batch)
    else:
        items.extend(_objects(batch))
    return position


def _objects(batch):
    run, context = batch
    return run.objects(context, _letter, classes["LTChar"])


def _letter(cls, context, index, matrix, adv, upright, bbox, vertical):
    obj = object.__new__(cls)
    obj._text = context[0][index]
    obj.matrix = matrix
    obj.fontname = context[2]
    obj.ncs = context[3]
    obj.graphicstate = context[4]
    obj.adv = adv
    obj.upright = upright
    obj.x0, obj.y0, obj.x1, obj.y1 = bbox
    obj.width = obj.x1 - obj.x0
    obj.height = obj.y1 - obj.y0
    obj.bbox = bbox
    obj.size = obj.width if vertical else obj.height
    return obj


class _Pending(list):
    """Runs belonging to a private page until the converter exposes it."""

    params = None
