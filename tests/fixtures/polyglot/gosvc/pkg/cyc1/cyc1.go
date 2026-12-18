package cyc1

import "example.com/gosvc/pkg/cyc2"

func Cycle(v int) int {
	return cyc2.Back(v) + 1
}

func FromCyc1(v int) int {
	return v * 3
}