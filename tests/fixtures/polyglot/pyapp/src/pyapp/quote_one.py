def total_price(price, rate):
    fee = price * rate / 100
    subtotal = price + fee
    rounded = round(subtotal * 100) / 100
    return max(rounded, 0)