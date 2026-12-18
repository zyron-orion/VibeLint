"""Holdout dead-code cases (internal symbols only are eligible)."""


def _rounds_up(value):
    return value + 1


def _used_in_public(value):
    return value * 2


def public_runner(value):
    return _used_in_public(value) + _helper_callback_target(value)


def _helper_callback_target(value):
    return value - 1


def apply(value, fn):
    return fn(value)


def invoke_callback(value):
    return apply(value, _registered_callback)


def register(fn):
    return fn


@register
def _registered_callback(value):
    return value * 3


def _tail_helper(n):
    if n <= 1:
        return 1
    return n * _tail_helper(n - 1)


def _exported_public(value):
    return value + 5


class Counter:
    def __init__(self, start=0):
        self.value = start

    def __hidden(self):
        return self.value + 2

    def unused_method(self):
        return self.value + 3
