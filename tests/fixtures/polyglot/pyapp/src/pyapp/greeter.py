from __future__ import annotations

from typing import TYPE_CHECKING

if TYPE_CHECKING:
    from .models import Profile


def _internal_fee(amount, rate):
    fee = amount * rate / 100
    subtotal = amount + fee
    return round(subtotal * 100) / 100


def greet(name: str) -> str:
    return f"hello {name}"


def _spare_helper(x):
    return x + 1


def compute(amount, rate, label):
    total = 0
    if amount > 0 and rate > 0:
        for i in range(3):
            if i % 2 == 0 or i == label:
                total += i
    elif amount < 0:
        total = -1
    try:
        total += _internal_fee(amount, rate)
    except ValueError:
        total = 0
    return total


def describe(profile: Profile) -> str:
    return profile.name