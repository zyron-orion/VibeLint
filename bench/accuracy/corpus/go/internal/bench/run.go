package bench

// RunAll references every public benchmark function so only the reviewed
// dead-code cases remain unreferenced.

func RunAll() int {
	ch := make(chan int, 1)
	values := []int{1, 2, 3}
	total := 0
	if SimpleBool(true, false, true) {
		total++
	}
	total += SwitchCommand("start")
	total += TypeSwitchValue(1)
	total += SelectChannel(ch)
	total += LoopsRange(values)
	total += ClosureOuter(1)
	total += DeferClosure(1)
	if AndOrChain(true, true, false, true) {
		total++
	}
	total += NestedSwitch(1)
	total += AtLimit(3)
	total += OverLimit(3)
	total += CloneAlpha(values, 1)
	total += CloneBeta(values, 1)
	total += CloneGamma(values, 1)
	total += CloneDelta(values, 2)
	total += CloneEpsilon(values, 2)
	total += CloneChangedConstant(values, 2)
	total += CloneExactOne(values, 2)
	total += CloneExactTwo(values, 2)
	total += CloneZeta(values, 1)
	total += TinyPairA(1)
	total += TinyPairB(1)
	total += RunDeadCases()
	return total
}
