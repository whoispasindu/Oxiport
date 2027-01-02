"""Compare mixed input, seed schemas, and partial results with genson."""

import random
from collections import defaultdict

import pytest

import oxiport_genson as port


def sample(rng, depth=0):
    scalars = [None, False, True, 0, 2.5, "x", "\ud800", 1 << 80]
    choice = rng.randrange(4) if depth < 4 else 0
    if choice == 1:
        return [sample(rng, depth + 1) for _ in range(rng.randrange(5))]
    if choice == 2:
        keys = rng.sample(["zero", "one", "two", "three", "\u03b2", "\U0001f642"], rng.randrange(5))
        return {key: sample(rng, depth + 1) for key in keys}
    return rng.choice(scalars)


def state(value):
    if isinstance(value, defaultdict):
        return "defaultdict", state(value.default_factory), [(key, state(item)) for key, item in value.items()]
    if isinstance(value, dict):
        return type(value).__name__, [(key, state(item)) for key, item in value.items()]
    if isinstance(value, list):
        return [state(item) for item in value]
    if isinstance(value, type):
        return value.__name__
    if hasattr(value, "__dict__"):
        return type(value).__name__, state(vars(value))
    return value


def outcome(module, seed, objects):
    builder = module.SchemaBuilder(schema_uri=False)
    if seed is not None:
        builder.add_schema(seed)
    results = []
    for obj in objects:
        try:
            builder.add_object(obj)
        except (module.SchemaGenerationError, TypeError) as error:
            results.append((type(error).__name__, str(error), error.__context__ is None))
        results.append(builder.to_json())
        results.append(state(builder._root_node))
    return results


@pytest.mark.parametrize("seed", [5, 24, 144])
def test_random_objects(original, seed):
    rng = random.Random(seed)
    for _ in range(50):
        records = [{key: sample(rng, 2) for key in rng.sample(["a", "b", "c"], rng.randrange(4))} for _ in range(15)]
        objects = [records, sample(rng), [0, ()], sample(rng), {"tricky": {"\ud800": 1}}]
        assert outcome(port, None, objects) == outcome(original, None, objects)


@pytest.mark.parametrize(
    "schema, objects",
    [
        ({"description": "seed"}, [[], [1, "x"], {"id": 0}]),
        ({"type": "array", "items": [{"type": "null"}]}, [[None, 2], [], [1.0, {}]]),
        ({"type": "object", "patternProperties": {"^p": {"type": "string"}}}, [{"p1": 3}, {"unmatched": False}]),
        ({"type": "object", "properties": {"a": {"type": "number"}}, "required": ["a"]}, [{"b": None}, {}]),
    ],
)
def test_seeded(original, schema, objects):
    assert outcome(port, schema, objects) == outcome(original, schema, objects)
