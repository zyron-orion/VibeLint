"""Dynamic lookup and decorator-registration cases."""

REGISTRY = []


def register(func):
    REGISTRY.append(func)
    return func


@register
def _registered_handler():
    return 9


def dynamic_dispatch(name):
    return globals()[name]()


def _dynamic_target():
    return 7
