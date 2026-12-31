"""Measure language operations separately from schema and execution work."""

import pytest

import oxiport_graphql as port

QUERY = """query ProductPage($id: ID!, $first: Int = 10, $withReviews: Boolean!) {
  product(id: $id) {
    id
    name
    description
    price { amount currency }
    seller { id name rating }
    reviews(first: $first) @include(if: $withReviews) {
      edges { node { id text author { id name } } }
      pageInfo { endCursor hasNextPage }
    }
  }
}"""
LARGE = "".join(
    f'type Product{i} {{ id: ID! name: String! price(currency: String = "USD"): Float! tags: [String!]! }}\n'
    for i in range(200)
)
SMALL = "type Query { items: [Item!]! } type Item { id: Int! name: String! }"
ITEMS = "{ items { id name } }"
ROOT = {"items": [{"id": i, "name": f"Item {i}"} for i in range(50)]}


@pytest.fixture(scope="session")
def original():
    return pytest.importorskip("graphql")


def syntax_error(lib):
    try:
        lib.parse("query Broken { item(id: ) }")
    except lib.GraphQLSyntaxError:
        return


def calls(lib):
    query = lib.parse(QUERY)
    large = lib.parse(LARGE)
    schema = lib.build_schema(SMALL)
    items = lib.parse(ITEMS)
    return {
        "parse": lambda: lib.parse(QUERY),
        "no_location": lambda: lib.parse(QUERY, no_location=True),
        "print_ast": lambda: lib.print_ast(query),
        "tiny": lambda: lib.parse("{ hello }"),
        "parse_schema": lambda: lib.parse(LARGE),
        "print_schema": lambda: lib.print_ast(large),
        "parse_value": lambda: lib.parse_value('{active: true, names: ["A", "B"], count: 42}'),
        "strip": lambda: lib.strip_ignored_characters(QUERY),
        "build_schema": lambda: lib.build_schema(SMALL),
        "validate": lambda: lib.validate(schema, items),
        "graphql_sync": lambda: lib.graphql_sync(schema, ITEMS, root_value=ROOT),
        "syntax_error": lambda: syntax_error(lib),
    }


@pytest.mark.parametrize("which", ["original", "port"])
@pytest.mark.parametrize(
    "op",
    [
        "parse",
        "no_location",
        "print_ast",
        "tiny",
        "parse_schema",
        "print_schema",
        "parse_value",
        "strip",
        "build_schema",
        "validate",
        "graphql_sync",
        "syntax_error",
    ],
)
def test_bench(benchmark, original, which, op):
    benchmark(calls(port if which == "port" else original)[op])
