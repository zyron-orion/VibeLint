"""Reviewed duplicate and near-duplicate function cases."""


def clone_alpha(items, limit):
    total = 0
    kept = 0
    for item in items:
        if item > limit:
            total += item
            kept += 1
        else:
            total -= item
    if kept == 0:
        return 0
    return total + kept


def clone_beta(records, cap):
    accum = 0
    count = 0
    for record in records:
        if record > cap:
            accum += record
            count += 1
        else:
            accum -= record
    if count == 0:
        return 0
    return accum + count


def clone_gamma(records, cap):
    accum = 0
    count = 0
    for record in records:
        if record >= cap:
            accum += record
            count += 1
        else:
            accum -= record
    if count == 0:
        return 0
    return accum + count


def clone_delta(values, floor):
    best = 0
    hits = 0
    for value in values:
        if value < floor:
            best += floor - value
            hits += 1
        else:
            best += value - floor
    if hits > 3:
        return best * 2
    return best


def clone_epsilon(numbers, baseline):
    result = 0
    matches = 0
    for number in numbers:
        if number < baseline:
            result += baseline - number
            matches += 1
        else:
            result += number - baseline
    if matches > 3:
        return result * 2
    return result


def clone_changed_constant(numbers, baseline):
    result = 0
    matches = 0
    for number in numbers:
        if number < baseline:
            result += baseline - number
            matches += 1
        else:
            result += number - baseline
    if matches > 4:
        return result * 2
    return result


def clone_exact_one(rows, factor):
    total = 0
    index = 0
    while index < len(rows):
        value = rows[index]
        if value % 2 == 0:
            total += value * factor
        else:
            total -= value
        index += 1
    if total < 0:
        total = 0
    return total


def clone_exact_two(rows, factor):
    total = 0
    index = 0
    while index < len(rows):
        value = rows[index]
        if value % 2 == 0:
            total += value * factor
        else:
            total -= value
        index += 1
    if total < 0:
        total = 0
    return total


def tiny_pair_a(value):
    return value + 1


def tiny_pair_b(other):
    return other + 1
