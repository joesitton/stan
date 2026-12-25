+++
title = "Put public code first, and helpers below their callers"
tier = "core"
applies = ["**/*.py", "**/*.ts", "**/*.tsx", "**/*.mts", "**/*.cts", "**/*.go", "**/*.rs"]

[[enforce]]
tool = "conga"

# conga also moves constants and constructors to their place, but doesn't report them.
[[enforce]]
tool = "golangci-lint"
linters = ["decorder", "funcorder"]
settings = { decorder = { dec-order = ["type", "const", "var", "func"], disable-dec-order-check = false } }
+++

A file then reads from top to bottom: what it offers comes first, and how it
works follows in the order you need it. `mise run format` moves the code.

## Bad

```python
"""Greet people."""


def _polite(name: str) -> str:
    return f"dear {name}"


def greet(name: str) -> str:
    """Return a greeting."""
    return f"Hello, {_polite(name)}"
```

```typescript
// Greet people.

function polite(name: string): string {
  return `dear ${name}`
}

export function greet(name: string): string {
  return `Hello, ${polite(name)}`
}
```

```go
// Package greetings greets people.
package greetings

func polite(name string) string {
	return "dear " + name
}

// Greet returns a greeting.
func Greet(name string) string {
	return word + ", " + polite(name)
}

const word = "Hello"
```

```go
// Package greetings greets people.
package greetings

// Greeter knows how to greet.
type Greeter struct {
	word string
}

// Greet returns a greeting.
func (g *Greeter) Greet(name string) string {
	return g.word + ", " + name
}

// NewGreeter makes a greeter that starts with a word.
func NewGreeter(word string) *Greeter {
	return &Greeter{word: word}
}
```

```rust
//! Greet people.

fn polite(name: &str) -> String {
    format!("dear {name}")
}

/// Return a greeting.
pub fn greet(name: &str) -> String {
    format!("Hello, {}", polite(name))
}
```

## Good

```python
"""Greet people."""


def greet(name: str) -> str:
    """Return a greeting."""
    return f"Hello, {_polite(name)}"


def _polite(name: str) -> str:
    return f"dear {name}"
```

```typescript
// Greet people.

export function greet(name: string): string {
  return `Hello, ${polite(name)}`
}

function polite(name: string): string {
  return `dear ${name}`
}
```

```go
// Package greetings greets people.
package greetings

const word = "Hello"

// Greet returns a greeting.
func Greet(name string) string {
	return word + ", " + polite(name)
}

func polite(name string) string {
	return "dear " + name
}
```

```rust
//! Greet people.

/// Return a greeting.
pub fn greet(name: &str) -> String {
    format!("Hello, {}", polite(name))
}

fn polite(name: &str) -> String {
    format!("dear {name}")
}
```
