+++
title = "Handle every value in a switch"
tier = "core"
applies = ["**/*.go"]

[[enforce]]
tool = "golangci-lint"
linters = ["exhaustive"]
+++

When someone adds a value, lint then shows every switch that has to decide about
it. A `default` doesn't replace a value, because it would hide the new one.

## Bad

```go
// Package notes sorts notes.
package notes

// State says what happened to a note.
type State int

// The states of a note.
const (
	Open State = iota
	Done
	Dropped
)

// Label returns the word for a state.
func Label(state State) string {
	switch state {
	case Open:
		return "open"
	case Done:
		return "done"
	}
	return ""
}
```

## Good

```go
// Package notes sorts notes.
package notes

// State says what happened to a note.
type State int

// The states of a note.
const (
	Open State = iota
	Done
	Dropped
)

// Label returns the word for a state.
func Label(state State) string {
	switch state {
	case Open:
		return "open"
	case Done:
		return "done"
	case Dropped:
		return "dropped"
	}
	return ""
}
```
