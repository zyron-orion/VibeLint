"""Holdout clone cases: renamed Type-2 clones, one exact Type-1 pair and negatives."""


def path_alpha(records, scale):
    acc = 0
    for record in records:
        if record > 0:
            acc += record * scale
        else:
            acc -= scale
    if acc < 0:
        acc = 0
    return acc


def path_beta(values, weight):
    result = 0
    for value in values:
        if value > 0:
            result += value * weight
        else:
            result -= weight
    if result < 0:
        result = 0
    return result


def path_gamma(values, weight):
    result = 0
    for value in values:
        if value >= 0:
            result += value * weight
        else:
            result -= weight
    if result < 0:
        result = 0
    return result


def path_changed_literal(values, weight):
    result = 0
    for value in values:
        if value > 0:
            result += value * weight
        else:
            result -= weight
    if result < 1:
        result = 0
    return result


def exact_left(records, width):
    acc = 0
    idx = 0
    while idx < len(records):
        item = records[idx]
        if item % 2 == 0:
            acc += item * width
        else:
            acc -= item
        idx += 1
    if acc < 0:
        acc = 0
    return acc


def exact_right(records, width):
    acc = 0
    idx = 0
    while idx < len(records):
        item = records[idx]
        if item % 2 == 0:
            acc += item * width
        else:
            acc -= item
        idx += 1
    if acc < 0:
        acc = 0
    return acc


def tight_left(items):
    return items[0] if items else 0


def tight_right(items):
    return items[0] if items else 0
