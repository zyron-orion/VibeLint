package bench

// Reviewed cyclomatic-complexity cases (threshold: strictly above 10).

func SimpleBool(a, b, c bool) bool {
	return a && b || c
}

func SwitchCommand(cmd string) int {
	switch cmd {
	case "start":
		return 1
	case "stop", "pause":
		return 2
	default:
		return 0
	}
}

func TypeSwitchValue(v any) int {
	switch v.(type) {
	case int, int64:
		return 1
	case string:
		return 2
	}
	return 0
}

func SelectChannel(ch chan int) int {
	select {
	case <-ch:
		return 1
	case ch <- 2:
		return 2
	default:
		return 0
	}
}

func LoopsRange(items []int) int {
	total := 0
	for i := 0; i < len(items); i++ {
		if items[i] > 0 {
			total++
		}
	}
	for _, item := range items {
		total += item
	}
	return total
}

func ClosureOuter(a int) int {
	fn := func(x int) int {
		if x > 0 {
			return 1
		}
		return 0
	}
	if a > 0 {
		return fn(a)
	}
	return 0
}

func DeferClosure(a int) int {
	defer func() { _ = a }()
	if a > 0 {
		return 1
	}
	return 0
}

func AndOrChain(a, b, c, d bool) bool {
	return a && b || c && d
}

func NestedSwitch(a int) int {
	switch a {
	case 1:
		if a > 0 {
			return 1
		}
		return 2
	default:
		return 0
	}
}

func AtLimit(n int) int {
	score := 0
	if n == 0 {
		score += 1
	}
	if n == 1 {
		score += 1
	}
	if n == 2 {
		score += 1
	}
	if n == 3 {
		score += 1
	}
	if n == 4 {
		score += 1
	}
	if n == 5 {
		score += 1
	}
	if n == 6 {
		score += 1
	}
	if n == 7 {
		score += 1
	}
	if n == 8 {
		score += 1
	}
	return score
}

func OverLimit(n int) int {
	score := 0
	if n == 0 {
		score += 1
	}
	if n == 1 {
		score += 1
	}
	if n == 2 {
		score += 1
	}
	if n == 3 {
		score += 1
	}
	if n == 4 {
		score += 1
	}
	if n == 5 {
		score += 1
	}
	if n == 6 {
		score += 1
	}
	if n == 7 {
		score += 1
	}
	if n == 8 {
		score += 1
	}
	if n == 9 {
		score += 1
	}
	return score
}
