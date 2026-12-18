"""Holdout complexity cases (threshold strictly above 10)."""


def ternary_choice(flag):
    return "a" if flag else "b"


def loop_and_branch(values):
    acc = 0
    for value in values:
        if value > 0:
            acc += value
    while acc > 100:
        acc //= 2
    return acc


def boundary_at_limit(n):
    score = 0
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


def boundary_over_limit(n):
    score = 0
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
    if n == 10:
        score += 1
    return score
