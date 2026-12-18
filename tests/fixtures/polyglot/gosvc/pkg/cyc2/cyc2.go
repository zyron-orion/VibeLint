package cyc2

import "example.com/gosvc/pkg/cyc1"

func Back(v int) int {
	return cyc1.FromCyc1(v) + 1
}