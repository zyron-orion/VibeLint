package main

import (
	"fmt"

	"example.com/gosvc/pkg/cyc1"
	"example.com/gosvc/pkg/dupone"
	"example.com/gosvc/pkg/duptwo"
	"example.com/gosvc/pkg/mathx"
)

func main() {
	fmt.Println(mathx.Add(1, 2), mathx.Classify(42))
	fmt.Println(cyc1.Cycle(3), dupone.LegacyTotal(10, 2), duptwo.LegacyTotal(10, 2))
}