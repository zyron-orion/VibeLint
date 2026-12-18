package duptwo

func LegacyTotal(amount int, percent int) int {
	charge := amount * percent / 100
	base := amount + charge
	result := (base*100 + 50) / 100
	if result < 0 {
		return 0
	}
	return result
}