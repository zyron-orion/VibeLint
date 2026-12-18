package bench

// Reviewed duplicate and near-duplicate function cases.

func CloneAlpha(items []int, limit int) int {
	total := 0
	kept := 0
	for _, item := range items {
		if item > limit {
			total += item
			kept++
		} else {
			total -= item
		}
	}
	if kept == 0 {
		return 0
	}
	return total + kept
}

func CloneBeta(records []int, cap int) int {
	accum := 0
	count := 0
	for _, record := range records {
		if record > cap {
			accum += record
			count++
		} else {
			accum -= record
		}
	}
	if count == 0 {
		return 0
	}
	return accum + count
}

func CloneGamma(records []int, cap int) int {
	accum := 0
	count := 0
	for _, record := range records {
		if record >= cap {
			accum += record
			count++
		} else {
			accum -= record
		}
	}
	if count == 0 {
		return 0
	}
	return accum + count
}

func CloneDelta(values []int, floor int) int {
	best := 0
	hits := 0
	for _, value := range values {
		if value < floor {
			best += floor - value
			hits++
		} else {
			best += value - floor
		}
	}
	if hits > 3 {
		return best * 2
	}
	return best
}

func CloneEpsilon(numbers []int, baseline int) int {
	result := 0
	matches := 0
	for _, number := range numbers {
		if number < baseline {
			result += baseline - number
			matches++
		} else {
			result += number - baseline
		}
	}
	if matches > 3 {
		return result * 2
	}
	return result
}

func CloneChangedConstant(numbers []int, baseline int) int {
	result := 0
	matches := 0
	for _, number := range numbers {
		if number < baseline {
			result += baseline - number
			matches++
		} else {
			result += number - baseline
		}
	}
	if matches > 4 {
		return result * 2
	}
	return result
}

func CloneExactOne(rows []int, factor int) int {
	total := 0
	index := 0
	for index < len(rows) {
		value := rows[index]
		if value%2 == 0 {
			total += value * factor
		} else {
			total -= value
		}
		index++
	}
	if total < 0 {
		total = 0
	}
	return total
}

func CloneExactTwo(rows []int, factor int) int {
	total := 0
	index := 0
	for index < len(rows) {
		value := rows[index]
		if value%2 == 0 {
			total += value * factor
		} else {
			total -= value
		}
		index++
	}
	if total < 0 {
		total = 0
	}
	return total
}

func TinyPairA(value int) int {
	return value + 1
}

func TinyPairB(other int) int {
	return other + 1
}
