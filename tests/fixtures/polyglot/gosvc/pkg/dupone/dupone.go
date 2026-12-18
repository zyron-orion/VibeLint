package dupone

func LegacyTotal(price int, rate int) int {
	fee := price * rate / 100
	subtotal := price + fee
	rounded := (subtotal*100 + 50) / 100
	if rounded < 0 {
		return 0
	}
	return rounded
}