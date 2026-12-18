from .clone_other import clone_zeta
from .clones import (
    clone_alpha,
    clone_beta,
    clone_changed_constant,
    clone_delta,
    clone_epsilon,
    clone_exact_one,
    clone_exact_two,
    clone_gamma,
    tiny_pair_a,
    tiny_pair_b,
)
from .complexity import (
    at_limit,
    comprehension_filter,
    cond_ternary,
    except_handlers,
    inner_branch,
    lambda_factory,
    loop_points,
    match_cases,
    outer_with_nested,
    over_limit,
    simple_bool,
    with_assert_for,
)
from .dead import public_uses_helper, use_callback
from .dynamic_cases import dynamic_dispatch

FUNCTIONS = [
    simple_bool,
    cond_ternary,
    loop_points,
    except_handlers,
    match_cases,
    outer_with_nested,
    inner_branch,
    comprehension_filter,
    with_assert_for,
    lambda_factory,
    at_limit,
    over_limit,
    clone_alpha,
    clone_beta,
    clone_gamma,
    clone_delta,
    clone_epsilon,
    clone_changed_constant,
    clone_exact_one,
    clone_exact_two,
    clone_zeta,
    tiny_pair_a,
    tiny_pair_b,
]

if __name__ == "__main__":
    print(len(FUNCTIONS), public_uses_helper(), use_callback()[0], dynamic_dispatch("_dynamic_target"))
