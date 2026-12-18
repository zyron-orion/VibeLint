from .pipe_a import shared_a


def step_b(value):
    return shared_a(value) + 1