package mathx

func Add(a, b int) int {
	return helper(a) + b
}

func helper(x int) int {
	return x * 2
}

func spareHelper(x int) int {
	return x + 1
}

func Classify(n int) string {
	switch {
	case n < 0:
		return "neg"
	case n == 0:
		return "zero"
	default:
		if n > 10 && n < 100 {
			return "big"
		}
		if n >= 100 || n == 7 {
			return "edge"
		}
		for i := 0; i < n; i++ {
			if i%2 == 0 {
				return "even"
			}
		}
		return "small"
	}
}