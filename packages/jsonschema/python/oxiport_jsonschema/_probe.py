"""Compares the way the Rust code follows references with the installed version of `referencing`."""

from __future__ import annotations

from typing import Any, Callable

from referencing import Registry, jsonschema

_ID, _FULL = "http://localhost/root", "http://localhost/other"
_INNER = {"$id": "inner", "$anchor": "here", "$dynamicAnchor": "there", "not": {"$id": "deep", "items": {}}}
_MODERN = {
    "$id": _ID,
    "$recursiveAnchor": True,
    "$dynamicAnchor": "there",
    "$defs": {"a": _INNER, "b/c": [{}, {"x": 1}], "d": {"$ref": "#", "$id": "hidden"}},
    "items": {"$id": "items", "x": {}},
    "allOf": [{"$id": "all", "x": {}}],
    "dependencies": {"$id": "dependencies", "x": {}},
    "if": {"$id": "if", "x": {}},
    "extends": [{"$id": "extends", "x": {}}],
    "properties": {"a": {"$id": "#name", "x": {}}, "items": {"$id": "p", "x": {}}},
    "unknown": {"a": {"$id": "unknown", "x": {}}},
}
_OTHER = {"$id": _FULL, "$recursiveAnchor": True, "$dynamicAnchor": "there", "$defs": {"a": {"$anchor": "z"}}}
_REFERENCES = [
    "#",
    "#/$defs/a",
    "#/$defs/b~1c/1/x",
    "#/%24defs/a/not/items",
    "#/$defs/d",
    "#/items/x",
    "#/allOf/0/x",
    "#/dependencies/x",
    "#/if/x",
    "#/extends/0/x",
    "#/properties/a/x",
    "#/properties/items/x",
    "#/unknown/a/x",
    "#here",
    "#there",
    "#name",
    "#nowhere",
    "#/nowhere",
    "inner",
    "inner#here",
    "deep",
    "hidden",
    "other",
    "other#there",
    "other#/$defs/a",
    "missing",
    "$recursiveRef",
]
_DRAFTS = ("DRAFT3", "DRAFT4", "DRAFT6", "DRAFT7", "DRAFT201909", "DRAFT202012")


def _with_old_names(schema: Any) -> Any:
    if isinstance(schema, dict):
        return {"id" if key == "$id" else key: _with_old_names(value) for key, value in schema.items()}
    return [_with_old_names(each) for each in schema] if isinstance(schema, list) else schema


def describe(resolved: Any) -> tuple[Any, str, list[str]]:
    """The schema, its base URI and the URIs around it, of which only the outermost of each kind count."""
    around: list[str] = []
    for uri, _ in resolved.resolver.dynamic_scope():
        if uri in around:
            around.remove(uri)
        around.append(uri)
    return resolved.contents, resolved.resolver._base_uri, around


def _look_up(resolver: Any, reference: str) -> Any:
    if reference == "$recursiveRef":
        return jsonschema.lookup_recursive_ref(resolver)
    return resolver.lookup(reference)


def is_same(resolve: Callable[[Any, str], Any], resolver: Any, reference: str) -> tuple[bool, Any]:
    """Whether both find the same, and the resolver to go on with."""
    found = resolve(resolver, reference)
    try:
        resolved = _look_up(resolver, reference)
    except Exception:
        return found is None, None
    if found is None:
        return True, resolved.resolver
    contents, base, around = describe(resolved)
    return found[0] is contents and found[1:] == (base, around), resolved.resolver


def agrees(resolve: Callable[[Any, str], Any]) -> bool:
    """Whether the Rust code finds the same schemas as `referencing` in all drafts."""
    for draft in _DRAFTS:
        specification = getattr(jsonschema, draft)
        root, other = (_with_old_names(each) if draft in _DRAFTS[:2] else each for each in (_MODERN, _OTHER))
        registry = Registry().with_resource(_FULL, specification.create_resource(other))
        start = registry.resolver_with_root(specification.create_resource(root))
        for reference in _REFERENCES:
            same, resolver = is_same(resolve, start, reference)
            if not same:
                return False
            if resolver is None:
                continue
            for second in ("#", "#there", "inner", _FULL + "#there", _ID, "$recursiveRef"):
                if not is_same(resolve, resolver, second)[0]:
                    return False
    return True
