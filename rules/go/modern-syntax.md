+++
title = "Use what newer Go versions offer"
tier = "guideline"
applies = ["**/*.go"]

[[enforce]]
tool = "golangci-lint"
linters = ["modernize"]
+++

The newer form is usually shorter and leaves less to get wrong. The `go` line in
`go.mod` decides which forms the repo can use.

## Bad

```go
// Package notes numbers notes.
package notes

// Numbers returns the numbers below a limit.
func Numbers(limit int) []int {
	numbers := make([]int, 0, limit)
	for i := 0; i < limit; i++ {
		numbers = append(numbers, i)
	}
	return numbers
}
```

## Good

```go
// Package notes numbers notes.
package notes

// Numbers returns the numbers below a limit.
func Numbers(limit int) []int {
	numbers := make([]int, 0, limit)
	for i := range limit {
		numbers = append(numbers, i)
	}
	return numbers
}
```
