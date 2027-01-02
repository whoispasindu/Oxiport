"""Keep unobserved text in runs until output or inspection."""

import logging
import sys

from . import _fast

classes = _fast.classes
modules = _fast.modules


def expose(device):
    state = object.__getattribute__(device, "__dict__")
    stack = state.get("_stack")
    parents = stack if type(stack) is list else ()
    for page in (*parents, state.get("cur_item")):
        if type(page) in (classes.get("LTPage"), classes.get("LTFigure")):
            _expand(page)


def _expand(page):
    items = vars(page).get("_objs")
    if type(items) is not _fast._Pending:
        return
    out = []
    for part in items:
        if type(part) is tuple:
            out.extend(_fast._objects(part))
        else:
            _expand(part)
            out.append(part)
    page._objs = out
    if items.params is not None:
        page.analyze(items.params)


def begin(device):
    if type(device) is not classes.get("TextConverter") or not _fast.guard.ready():
        return
    state = object.__getattribute__(device, "__dict__")
    if state.get("imagewriter") is not None or not _fast._ordinary(device) or type(state.get("_stack")) is not list:
        return
    if any(
        log.isEnabledFor(logging.DEBUG)
        for log in (
            modules["converter"].log,
            modules["cmapdb"].log,
            modules["pdfdevice"].logger,
            modules["layout"].logger,
            logging.getLogger(),
        )
    ):
        return
    if type(state["cur_item"]) is classes["LTPage"]:
        state["cur_item"]._objs = _fast._Pending()


def figure(device, name=None, bbox=None, matrix=None):
    if type(device) is not classes.get("TextConverter"):
        return False
    state = object.__getattribute__(device, "__dict__")
    page = state.get("cur_item")
    if (
        type(page) not in (classes["LTPage"], classes["LTFigure"])
        or type(page._objs) is not _fast._Pending
        or not _fast.guard.ready()
    ):
        return False
    if len(state["_stack"]) > 90:
        return False
    if matrix is None:
        if name is not None or type(page) is not classes["LTFigure"] or not state["_stack"]:
            return False
        device.cur_item = parent = state["_stack"].pop()
        parent.add(page)
    else:
        state["_stack"].append(page)
        device.cur_item = child = classes["LTFigure"](name, bbox, modules["converter"].mult_matrix(matrix, device.ctm))
        child._objs = _fast._Pending()
    return True


def _pieces(page, params, depth=0):
    if depth > 100:
        return None
    runs = []
    children = []
    for part in page._objs:
        if type(part) is tuple:
            runs.append(part)
        else:
            child = _pieces(part, params if params is not None and params.all_texts else None, depth + 1)
            if child is None:
                return None
            if params is None:
                prefix = _fast.library.text(_fast.guard, runs, page.bbox, None)
                if prefix is None:
                    return None
                children.extend(prefix[0])
                runs.clear()
            children.extend(child)
    made = _fast.library.text(_fast.guard, runs, page.bbox, params)
    if made is None:
        return None
    body, empty = made
    return children + body if params is None else body + children + empty


def end(device):
    if type(device) is not classes.get("TextConverter"):
        return False
    state = object.__getattribute__(device, "__dict__")
    page = state.get("cur_item")
    if (
        type(page) is not classes["LTPage"]
        or type(page._objs) is not _fast._Pending
        or state["_stack"]
        or not _fast.guard.ready()
    ):
        return False
    params = device.laparams
    if params is not None and (
        type(params) is not classes["LAParams"] or type(vars(params).get("all_texts")) is not bool
    ):
        return False
    if not _fast._ordinary(device) or sys.getrecursionlimit() < 500:
        return False
    pieces = _pieces(page, params)
    if pieces is None:
        return False
    _write(device, page, params, pieces)
    return True


def _write(device, page, params, pieces):
    if params is not None:
        saved = object.__new__(classes["LAParams"])
        vars(saved).update(vars(params))
        page._objs.params = saved
    device.pageno += 1
    if device.showpageno:
        device.write_text(f"Page {page.pageid}\n")
    if type(device.outfp) in (
        modules["converter"].io.StringIO,
        modules["converter"].io.BytesIO,
    ) and "write" not in vars(device.outfp):
        if pieces:
            device.write_text("".join(pieces))
    else:
        for piece in pieces:
            device.write_text(piece)
    device.write_text("\f")
