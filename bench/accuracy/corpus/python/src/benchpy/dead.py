"""Reviewed unused-symbol cases (internal functions and private methods)."""


def _unused_private():
    return 1


def _used_helper():
    return 2


def public_uses_helper():
    return _used_helper() + 1


def _callback_target(value):
    return value * 3


def use_callback():
    return [_callback_target(item) for item in (1, 2, 3)]


def _self_recursive(n):
    if n <= 0:
        return 0
    return _self_recursive(n - 1)


class Worker:
    def __init__(self):
        self.value = 1

    def __hidden(self):
        return self.value

    def public_method(self):
        return 2


def _exported_by_all():
    return 5


__all__ = ["_exported_by_all"]
