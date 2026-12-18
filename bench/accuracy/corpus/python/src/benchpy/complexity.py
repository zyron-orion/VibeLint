"""Reviewed cyclomatic-complexity cases (threshold: strictly above 10)."""


def simple_bool(a, b, c):
    return a and b or c


def cond_ternary(value):
    return 1 if value else 0


def loop_points(rows):
    total = 0
    for row in rows:
        total += row
    while total > 10:
        total -= 3
    if total < 0:
        return 0
    return total


def except_handlers(divisor):
    try:
        return 100 // divisor
    except ZeroDivisionError:
        return 1
    except TypeError:
        return 2


def match_cases(command):
    match command:
        case "start":
            return 1
        case "stop":
            return 2
        case _:
            return 0


def outer_with_nested(value):
    if value > 5:
        return inner_branch(value)
    return 0


def inner_branch(value):
    total = 0
    for item in range(value):
        if item % 2 == 0:
            total += item
    return total


def comprehension_filter(rows):
    return [row for row in rows if row > 0]


def with_assert_for(rows):
    with open(__file__, encoding="utf-8") as handle:
        handle.readline()
    assert rows is not None
    for row in rows:
        row += 1
    return rows


def lambda_factory(flag):
    transform = lambda value: value + 1 if flag else value - 1
    return transform


def at_limit(n):
    score = 0
    if n == 0:
        score += 1
    if n == 1:
        score += 1
    if n == 2:
        score += 1
    if n == 3:
        score += 1
    if n == 4:
        score += 1
    if n == 5:
        score += 1
    if n == 6:
        score += 1
    if n == 7:
        score += 1
    if n == 8:
        score += 1
    return score


def over_limit(n):
    score = 0
    if n == 0:
        score += 1
    if n == 1:
        score += 1
    if n == 2:
        score += 1
    if n == 3:
        score += 1
    if n == 4:
        score += 1
    if n == 5:
        score += 1
    if n == 6:
        score += 1
    if n == 7:
        score += 1
    if n == 8:
        score += 1
    if n == 9:
        score += 1
    return score
