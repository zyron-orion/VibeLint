package bench

// Reviewed unused-symbol cases (unexported functions and methods).

func unusedHelper() int {
	return 1
}

func usedHelper() int {
	return 2
}

func callbackTarget(value int) int {
	return value * 3
}

func apply(fn func(int) int, value int) int {
	return fn(value)
}

func callbackUse() int {
	return apply(callbackTarget, 4)
}

func selfOnly(n int) int {
	if n <= 0 {
		return 0
	}
	return selfOnly(n - 1)
}

func deferredTarget() int {
	return 8
}

func deferUse() int {
	defer deferredTarget()
	return 9
}

type hiddenWorker struct{}

func (hiddenWorker) unusedMethod() int {
	return 5
}

type ExportedWorker struct{}

func (ExportedWorker) ExportedMethod() int {
	return 6
}

func RunDeadCases() int {
	return usedHelper() + callbackUse() + deferUse() + ExportedWorker{}.ExportedMethod()
}
