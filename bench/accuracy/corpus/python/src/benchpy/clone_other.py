"""Cross-file duplicate member for the clone group."""


def clone_zeta(entries, bound):
    sum_value = 0
    kept_value = 0
    for entry in entries:
        if entry > bound:
            sum_value += entry
            kept_value += 1
        else:
            sum_value -= entry
    if kept_value == 0:
        return 0
    return sum_value + kept_value
