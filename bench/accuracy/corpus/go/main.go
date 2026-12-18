package main

import (
	"fmt"

	"example.com/benchgo/internal/bench"
)

func main() {
	fmt.Println(bench.RunAll())
}
