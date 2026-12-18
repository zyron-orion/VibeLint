from .pipe_b import step_b


def run():
    return step_b(1)


def shared_a(value):
    return value * 2