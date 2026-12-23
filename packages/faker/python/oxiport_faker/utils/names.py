def own_module(path: str) -> str:
    """Give the module in this package that stands for a module of Faker."""
    if path == "faker" or path.startswith("faker."):
        return "oxiport_" + path
    return path
