"""Converts texts with the Rust code, or says that the original code has to do it."""

from __future__ import annotations

import sys
from typing import Any

from ._plan import Plan, _core, find_plan, is_new, options
from .core import BlockState

_ROOM = 400


def version() -> str:
    """The version of the port."""
    if _core is not None:
        return _core.__version__
    from importlib import metadata

    return metadata.version("oxiport-mistune")


def _is_deep() -> bool:
    """Whether little is left of the stack, which changes what the original does."""
    try:
        sys._getframe(max(sys.getrecursionlimit() - _ROOM, 0))
    except ValueError:
        return False
    return True


def convert(md: Any, text: Any) -> Any:
    """Do what `Markdown.__call__` does. Gives nothing if the Rust code can not do it."""
    if type(text) is not str:
        return None
    plan = find_plan(md, len(text))
    if plan is None or _is_deep():
        return None
    if plan.has_calls or plan.output == "unrendered":
        found = _run(md, plan, text, BlockState())
        return None if found is None else found[0]
    choices = None
    if plan.output == "html":
        choices = plan.find_options()
        if choices is None:
            return None
    done = plan.core.run(text, None, choices, None)
    return None if done is None else done[0]


def parse(md: Any, text: Any, state: Any = None, is_own: bool = True) -> tuple[Any, BlockState] | None:
    """Do what `Markdown.parse` does. `is_own` tells that nobody else has the state."""
    if type(text) is not str:
        return None
    plan = find_plan(md, len(text))
    if plan is None or _is_deep():
        return None
    if state is None:
        state = BlockState()
    elif (plan.has_calls and not is_own) or not is_new(state):
        return None
    return _run(md, plan, text, state)


def _run(md: Any, plan: Plan, text: str, state: BlockState) -> tuple[Any, BlockState] | None:
    choices = side = None
    if plan.output == "html":
        choices = plan.find_options()
        if choices is None:
            return None
        if plan.has_calls:
            side = plan.renderer, options, lambda: plan.is_unchanged(md)
    done = plan.core.run(text, state.env["ref_links"], choices, side)
    if done is None:
        return None
    result, (state.src, length, tokens, env), rest = done
    state.cursor = state.cursor_max = length
    state.tokens += tokens
    state.env.update(env)
    if rest is not None:
        return _go_on(md, state, *rest), state
    if plan.output == "unrendered":
        result = md.renderer(iter(state.tokens), state)
        for hook in md.after_render_hooks:
            result = hook(md, result, state)
    return result, state


def _go_on(md: Any, state: BlockState, index: int, pieces: list[Any]) -> Any:
    """Finish the work of the Rust code after a function has changed what it does."""
    for token in md._iter_render(state.tokens[index:], state):
        pieces.append(md.renderer.render_token(token, state))
    result = "".join(pieces)
    for hook in md.after_render_hooks:
        result = hook(md, result, state)
    return result
