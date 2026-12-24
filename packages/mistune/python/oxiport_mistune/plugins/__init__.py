from importlib import import_module
from typing import TYPE_CHECKING, Dict, Protocol, Union, cast

if TYPE_CHECKING:
    from ..markdown import Markdown

_plugins = {
    "speedup": "oxiport_mistune.plugins.speedup.speedup",
    "strikethrough": "oxiport_mistune.plugins.formatting.strikethrough",
    "mark": "oxiport_mistune.plugins.formatting.mark",
    "insert": "oxiport_mistune.plugins.formatting.insert",
    "superscript": "oxiport_mistune.plugins.formatting.superscript",
    "subscript": "oxiport_mistune.plugins.formatting.subscript",
    "footnotes": "oxiport_mistune.plugins.footnotes.footnotes",
    "table": "oxiport_mistune.plugins.table.table",
    "url": "oxiport_mistune.plugins.url.url",
    "abbr": "oxiport_mistune.plugins.abbr.abbr",
    "def_list": "oxiport_mistune.plugins.def_list.def_list",
    "math": "oxiport_mistune.plugins.math.math",
    "ruby": "oxiport_mistune.plugins.ruby.ruby",
    "task_lists": "oxiport_mistune.plugins.task_lists.task_lists",
    "spoiler": "oxiport_mistune.plugins.spoiler.spoiler",
}


class Plugin(Protocol):
    def __call__(self, md: "Markdown") -> None: ...


_cached_modules: Dict[str, Plugin] = {}

PluginRef = Union[str, Plugin]  # reference to register a plugin


def import_plugin(name: PluginRef) -> Plugin:
    if callable(name):
        return name

    if name in _cached_modules:
        return _cached_modules[name]

    if name in _plugins:
        module_path, func_name = _plugins[name].rsplit(".", 1)
    else:
        module_path, func_name = name.rsplit(".", 1)
        if module_path.partition(".")[0] == "mistune":
            module_path = "oxiport_" + module_path

    module = import_module(module_path)
    plugin = cast(Plugin, getattr(module, func_name))
    _cached_modules[name] = plugin
    return plugin
