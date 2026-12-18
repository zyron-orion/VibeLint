package hold

func RunAll() int {
	data := []int{1, 2, 3}
	return BoundaryAtLimit(2) + BoundaryOverLimit(2) + ClonedPathAlpha(data, 2) +
		ClonedPathBeta(data, 2) + ClonedPathGamma(data, 2) + ClonedPathZeta(data, 2) +
		ExactLeft(data, 2) + ExactRight(data, 2) + DeadRun(2)
}

func BoundaryAtLimit(n int) int {
	score := 0
	if n == 1 {
		score++
	}
	if n == 2 {
		score++
	}
	if n == 3 {
		score++
	}
	if n == 4 {
		score++
	}
	if n == 5 {
		score++
	}
	if n == 6 {
		score++
	}
	if n == 7 {
		score++
	}
	if n == 8 {
		score++
	}
	if n == 9 {
		score++
	}
	return score
}

func BoundaryOverLimit(n int) int {
	score := 0
	if n == 1 {
		score++
	}
	if n == 2 {
		score++
	}
	if n == 3 {
		score++
	}
	if n == 4 {
		score++
	}
	if n == 5 {
		score++
	}
	if n == 6 {
		score++
	}
	if n == 7 {
		score++
	}
	if n == 8 {
		score++
	}
	if n == 9 {
		score++
	}
	if n == 10 {
		score++
	}
	return score
}

func ClonedPathAlpha(records []int, scale int) int {
	acc := 0
	for _, record := range records {
		if record > 0 {
			acc += record * scale
		} else {
			acc -= scale
		}
	}
	if acc < 0 {
		acc = 0
	}
	return acc
}

func ClonedPathBeta(values []int, weight int) int {
	result := 0
	for _, value := range values {
		if value > 0 {
			result += value * weight
		} else {
			result -= weight
		}
	}
	if result < 0 {
		result = 0
	}
	return result
}

func ClonedPathGamma(values []int, weight int) int {
	result := 0
	for _, value := range values {
		if value >= 0 {
			result += value * weight
		} else {
			result -= weight
		}
	}
	if result < 0 {
		result = 0
	}
	return result
}

func ClonedPathZeta(entries []int, multiplier int) int {
	total := 0
	for _, entry := range entries {
		if entry > 0 {
			total += entry * multiplier
		} else {
			total -= multiplier
		}
	}
	if total < 0 {
		total = 0
	}
	return total
}

func ExactLeft(records []int, width int) int {
	acc := 0
	idx := 0
	for idx < len(records) {
		item := records[idx]
		if item%2 == 0 {
			acc += item * width
		} else {
			acc -= item
		}
		idx++
	}
	if acc < 0 {
		acc = 0
	}
	return acc
}

func ExactRight(records []int, width int) int {
	acc := 0
	idx := 0
	for idx < len(records) {
		item := records[idx]
		if item%2 == 0 {
			acc += item * width
		} else {
			acc -= item
		}
		idx++
	}
	if acc < 0 {
		acc = 0
	}
	return acc
}
