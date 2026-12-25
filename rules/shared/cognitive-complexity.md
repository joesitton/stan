+++
title = "Keep functions simple enough to follow"
tier = "core"
applies = ["**/*.py", "**/*.ts", "**/*.tsx", "**/*.mts", "**/*.cts", "**/*.go"]

[[enforce]]
tool = "complexipy"
max = 15

[[enforce]]
tool = "biome"
rules = ["complexity/noExcessiveCognitiveComplexity"]
options = { maxAllowedComplexity = 15 }

[[enforce]]
tool = "golangci-lint"
linters = ["gocognit"]
settings = { gocognit = { min-complexity = 15 } }
+++

Cognitive complexity counts branches and loops, and counts them more the deeper
they are nested. Above 15, move a part with a clear purpose to its own function.

## Bad

```python
"""Total tables."""


def total(rows: list[list[int]]) -> int:
    """Add up the cells: odd ones, less the even ones above ten, and one for each other."""
    result = 0
    for row in rows:
        if row:
            for cell in row:
                if cell > 0:
                    if cell % 2:
                        result += cell
                    elif cell > 10:
                        result -= cell
                    else:
                        result += 1
    return result
```

```typescript
// Total tables.

export function total(rows: number[][]): number {
  let result = 0
  for (const row of rows) {
    if (row.length > 0) {
      for (const cell of row) {
        if (cell > 0) {
          if (cell % 2 === 1) {
            result += cell
          } else if (cell > 10) {
            result -= cell
          } else {
            result += 1
          }
        }
      }
    }
  }
  return result
}
```

```go
// Package tables totals tables.
package tables

// Total adds up the cells: odd ones, less the even ones above ten, and one for each other.
func Total(rows [][]int) int {
	result := 0
	for _, row := range rows {
		if len(row) > 0 {
			for _, cell := range row {
				if cell > 0 {
					if cell%2 == 1 {
						result += cell
					} else if cell > 10 {
						result -= cell
					} else {
						result++
					}
				}
			}
		}
	}
	return result
}
```

## Good

```python
"""Total tables."""


def total(rows: list[list[int]]) -> int:
    """Add up the cells: odd ones, less the even ones above ten, and one for each other."""
    return sum(_worth(cell) for row in rows for cell in row if cell > 0)


def _worth(cell: int) -> int:
    if cell % 2:
        return cell
    return -cell if cell > 10 else 1
```

```typescript
// Total tables.

export function total(rows: number[][]): number {
  const cells = rows.flat().filter((cell) => cell > 0)
  return cells.reduce((sum, cell) => sum + worth(cell), 0)
}

function worth(cell: number): number {
  if (cell % 2 === 1) {
    return cell
  }
  return cell > 10 ? -cell : 1
}
```

```go
// Package tables totals tables.
package tables

// Total adds up the cells: odd ones, less the even ones above ten, and one for each other.
func Total(rows [][]int) int {
	result := 0
	for _, row := range rows {
		for _, cell := range row {
			result += worth(cell)
		}
	}
	return result
}

func worth(cell int) int {
	switch {
	case cell <= 0:
		return 0
	case cell%2 == 1:
		return cell
	case cell > 10:
		return -cell
	default:
		return 1
	}
}
```
