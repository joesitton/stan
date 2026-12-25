+++
title = "Keep state in a struct, not in a global"
tier = "core"
applies = ["**/*.go"]

[[enforce]]
tool = "golangci-lint"
linters = ["gochecknoglobals"]
+++

Any function can change a global, so a reader can't tell what a call depends on,
and tests influence each other. A struct shows who owns the state.

## Bad

```go
// Package visits counts visits.
package visits

var count int

// Visit counts a visit, and returns how many there were.
func Visit() int {
	count++
	return count
}
```

## Good

```go
// Package visits counts visits.
package visits

// Counter knows how many visits there were.
type Counter struct {
	count int
}

// Visit counts a visit, and returns how many there were.
func (c *Counter) Visit() int {
	c.count++
	return c.count
}
```
