package hold

// Reviewed unused-symbol cases (unexported functions and methods).

func unusedSpare() int {
	return 1
}

func UsedSpare() int {
	return 2
}

func callbackSpare(value int) int {
	return value * 3
}

func applySpare(fn func(int) int, value int) int {
	return fn(value)
}

func callbackInvoker() int {
	return applySpare(callbackSpare, 4)
}

func selfCallLoop(n int) int {
	if n <= 0 {
		return 0
	}
	return selfCallLoop(n - 1)
}

func deferredSpare() int {
	return 8
}

func deferInvoker() int {
	defer deferredSpare()
	return 9
}

type hiddenCounter struct{}

func (hiddenCounter) spareMethod() int {
	return 5
}

type ExportedCounter struct{}

func (ExportedCounter) ExportedSpare() int {
	return 6
}

func DeadRun(n int) int {
	return UsedSpare() + callbackInvoker() + deferInvoker() + ExportedCounter{}.ExportedSpare() + n
}
