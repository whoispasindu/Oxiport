# Copyright 2014 Google Inc. All rights reserved.
#
# Licensed under the Apache License, Version 2.0 (the "License");
# you may not use this file except in compliance with the License.
# You may obtain a copy of the License at
#
#    http://www.apache.org/licenses/LICENSE-2.0
#
# Unless required by applicable law or agreed to in writing, software
# distributed under the License is distributed on an "AS IS" BASIS,
# WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
# See the License for the specific language governing permissions and
# limitations under the License.
#
# Changed for oxiport-json5: imports only.

"""A Rust-powered drop-in replacement for json5."""

try:
    from oxiport_json5 import _core

    if not _core.is_home():
        from oxiport_json5 import _plain as _core
except ImportError as error:
    if 'subinterpreter' not in str(error):
        raise
    from oxiport_json5 import _plain as _core

from oxiport_json5.lib import JSON5Encoder, QuoteStyle, dump, dumps, load, loads, parse
from oxiport_json5.version import VERSION, __version__

__oxiport_version__ = _core.__version__
__upstream_version__ = __version__

__all__ = [
    'VERSION',
    'JSON5Encoder',
    'QuoteStyle',
    '__version__',
    'dump',
    'dumps',
    'load',
    'loads',
    'parse',
]
