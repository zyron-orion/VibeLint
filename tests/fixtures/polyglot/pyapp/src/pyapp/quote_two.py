def quote_amount(amount, percent):
    charge = amount * percent / 100
    base = amount + charge
    result = round(base * 100) / 100
    return max(result, 0)