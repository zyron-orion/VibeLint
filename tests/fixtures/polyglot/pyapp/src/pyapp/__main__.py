from . import pipe_a, quote_one, quote_two
from .greeter import compute, describe, greet


if __name__ == "__main__":
    profile = describe(None)
    print(greet("world"), compute(100, 5, 2), pipe_a.run())
    print(quote_one.total_price(10, 2), quote_two.quote_amount(10, 2), profile)