package bench

// Cross-file duplicate member for the clone group.

func CloneZeta(entries []int, bound int) int {
	sumValue := 0
	keptValue := 0
	for _, entry := range entries {
		if entry > bound {
			sumValue += entry
			keptValue++
		} else {
			sumValue -= entry
		}
	}
	if keptValue == 0 {
		return 0
	}
	return sumValue + keptValue
}
