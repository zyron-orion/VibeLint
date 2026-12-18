"""Holdout cross-file clone member."""


def path_zeta(entries, multiplier):
    total = 0
    for entry in entries:
        if entry > 0:
            total += entry * multiplier
        else:
            total -= multiplier
    if total < 0:
        total = 0
    return total
