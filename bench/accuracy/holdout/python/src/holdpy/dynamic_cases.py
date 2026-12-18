"""Separate package so dynamic-lookup taint stays local to this tainted package."""


def _lookup_target(value):
    return value + 1


def dynamic_user(value):
    return getattr(_Mod(), "_lookup_target", lambda v: v)(value)


class _Mod:
    pass
