"""Compare parsed trees, errors, parser state, and wrappers against html5lib 1.1."""

import random

import pytest

import oxiport_html5lib as port


def _et_shape(root):
    """Iteratively serialize an ElementTree into a deterministic nested tuple."""
    stack = [(root, False, None)]
    results = {}
    next_id = 0
    ids = {}
    while stack:
        el, expanded, slot = stack.pop()
        if not expanded:
            key = ids.setdefault(id(el), len(ids))
            tag = el.tag if isinstance(el.tag, str) else repr(el.tag)
            my_slot = next_id
            next_id += 1
            results[my_slot] = [key, tag, list(el.attrib.items()), el.text, el.tail, []]
            if slot is not None:
                results[slot][5].append(my_slot)
            stack.append((el, True, my_slot))
            for child in reversed(list(el)):
                stack.append((child, False, my_slot))
        else:
            entry = results[slot]
            entry[5] = tuple(results.pop(c) for c in entry[5])
            results[slot] = tuple(entry)
    return results[0]


def _wrapper_shape(builder):
    """Record wrapper graph structure and element identities."""
    seen = {}

    def node_info(node):
        if node is None:
            return None
        key = id(node)
        if key in seen:
            return ("ref", seen[key])
        idx = len(seen)
        seen[key] = idx
        keys = list(vars(node))
        name = getattr(node, "_name", None)
        ns = getattr(node, "_namespace", None)
        nt = getattr(node, "nameTuple", None)
        children = tuple(node_info(c) for c in node._childNodes)
        parent_id = seen.get(id(node.parent)) if node.parent is not None else None
        return (type(node).__name__, idx, keys, name, ns, nt, parent_id, children)

    return (
        node_info(builder.document),
        tuple(node_info(n) for n in builder.openElements),
        tuple(node_info(n) for n in builder.activeFormattingElements),
        node_info(builder.headPointer),
        node_info(builder.formPointer),
    )


def _run_parse(lib, data, *, fragment=None, ns=True, full_tree=False, strict=False, scripting=False, wrappers=False):
    tb = lib.getTreeBuilder("etree", fullTree=full_tree)
    parser = lib.HTMLParser(tree=tb, strict=strict, namespaceHTMLElements=ns)
    try:
        if fragment is not None:
            tree = parser.parseFragment(data, container=fragment, scripting=scripting)
        else:
            tree = parser.parse(data, scripting=scripting)
    except Exception as exc:
        return ("err", type(exc).__name__, str(exc))
    state = (
        _et_shape(tree),
        parser.errors,
        parser.compatMode,
        parser.documentEncoding,
        parser.framesetOK,
        parser.firstStartTag,
        parser.phase.__class__.__name__,
    )
    if wrappers:
        return state + (_wrapper_shape(parser.tree),)
    return state


def _random_html(rng):
    tags = [
        "html",
        "head",
        "body",
        "title",
        "p",
        "div",
        "span",
        "b",
        "i",
        "a",
        "u",
        "em",
        "pre",
        "textarea",
        "table",
        "tbody",
        "tr",
        "td",
        "th",
        "caption",
        "colgroup",
        "col",
        "select",
        "option",
        "optgroup",
        "form",
        "input",
        "hr",
        "br",
        "li",
        "ul",
        "ol",
        "dd",
        "dt",
        "h1",
        "h2",
        "svg",
        "math",
        "desc",
        "mi",
        "foreignObject",
        "script",
        "style",
        "noscript",
        "frameset",
        "frame",
        "isindex",
        "image",
    ]
    texts = ["hello", " ", "\n ", "a&amp;b", "&#65;", "\x00", "foo\r\nbar", "<!-- c -->"]
    parts = []
    if rng.randrange(3) == 0:
        parts.append(rng.choice(["<!DOCTYPE html>", "<!DOCTYPE html PUBLIC 'html'>", "<!DOCTYPE bogus>"]))
    for _ in range(rng.randrange(1, 35)):
        kind = rng.randrange(5)
        tag = rng.choice(tags)
        if kind == 0:
            attr = rng.choice(["", " id='x'", " type='hidden'", " href='u' class='c'", " xlink:href='1'"])
            slash = "/" if rng.randrange(5) == 0 else ""
            parts.append(f"<{tag}{attr}{slash}>")
        elif kind == 1:
            parts.append(f"</{tag}>")
        elif kind == 2:
            parts.append(rng.choice(texts))
        elif kind == 3:
            parts.append(f"<![CDATA[{rng.choice(texts)}]]>")
        else:
            parts.append(f"<{tag} color='red'>")
    return "".join(parts)


@pytest.mark.parametrize("seed", [1, 17, 99])
@pytest.mark.parametrize("ns", [True, False])
def test_random_documents(seed, ns, original):
    rng = random.Random(seed)
    for idx in range(40):
        html = _random_html(rng)
        full_tree = bool(idx % 2)
        scripting = bool(idx % 3 == 0)
        wrappers = idx % 5 == 0
        assert _run_parse(port, html, ns=ns, full_tree=full_tree, scripting=scripting, wrappers=wrappers) == _run_parse(
            original, html, ns=ns, full_tree=full_tree, scripting=scripting, wrappers=wrappers
        )


@pytest.mark.parametrize(
    "container,seed",
    [
        ("div", 11),
        ("table", 12),
        ("tr", 13),
        ("select", 14),
        ("svg", 15),
        ("math", 16),
        ("textarea", 17),
        ("title", 18),
    ],
)
def test_random_fragments(container, seed, original):
    rng = random.Random(seed)
    for idx in range(15):
        html = _random_html(rng)
        wrappers = idx % 3 == 0
        assert _run_parse(port, html, fragment=container, wrappers=wrappers) == _run_parse(
            original, html, fragment=container, wrappers=wrappers
        )


@pytest.mark.parametrize(
    "doc",
    [
        "",
        "<!DOCTYPE html><p>a<b>c<i>d</b>e</i>",
        "<table>foo<tr><td>bar<td>baz</table>",
        "<svg><clipPath viewbox='0 0 1 1'><a xlink:href='x'></a></clipPath></svg>",
        "<math><mi>x</mi><annotation-xml encoding='text/html'><p>hi</p></annotation-xml></math>",
        "<isindex action='/s' prompt='Go:' name='old' id='1'>",
        "<p>\ud800</p>",
        b"<!DOCTYPE html><head>" + b" " * 1200 + b"<meta charset='utf-8'><p>\xc3\xa9</p>",
    ],
)
def test_tricky_cases_and_wrappers(doc, original):
    for ns in (True, False):
        assert _run_parse(port, doc, ns=ns, full_tree=True, wrappers=True) == _run_parse(
            original, doc, ns=ns, full_tree=True, wrappers=True
        )
    assert _run_parse(port, doc, strict=True) == _run_parse(original, doc, strict=True)
