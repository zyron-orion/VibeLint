"""Reviewed entry point. Keep the two unreferenced examples out of the caller."""
from .complexity import boundary_at_limit, boundary_over_limit, ternary_choice, loop_and_branch
from .clone_other import path_zeta
from .clones import (
    path_alpha, path_beta, path_gamma, path_changed_literal,
    exact_left, exact_right, tight_left, tight_right,
)
from .dead import (
    _used_in_public, _registered_callback, _exported_public, Counter,
)
from .dynamic_cases import dynamic_user

__all__ = ["run"]


def run(n):
    items = [n, -1, 0]
    total = boundary_at_limit(n) + boundary_over_limit(n) + len(ternary_choice(n))
    total += loop_and_branch(items)
    total += path_alpha(items, n) + path_beta(items, n) + path_zeta(items, n) + path_gamma(items, n)
    total += path_changed_literal(items, n) + exact_left(items, n) + exact_right(items, n)
    total += tight_left(items) + tight_right(items)
    total += _used_in_public(n) + _registered_callback(n)
    total += _exported_public(n) + dynamic_user(n)
    return total + Counter().unused_method()


if __name__ == "__main__":
    print(run(3))
