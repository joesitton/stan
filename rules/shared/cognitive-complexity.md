+++
title = "Keep functions simple enough to follow"
tier = "core"
applies = ["**/*.py", "**/*.ts", "**/*.tsx", "**/*.mts", "**/*.cts", "**/*.go", "**/*.rs"]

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

[[enforce]]
tool = "clippy"
deny = ["clippy::cognitive_complexity"]
settings = { cognitive-complexity-threshold = 15 }
+++

Cognitive complexity counts branches and loops, and counts them more the deeper
they are nested. Above 15, move a part with a clear purpose to its own function.
In Rust, Clippy counts a nested branch like any other.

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

```rust
//! Price parcels.

/// Add up the postage of parcels, without those that are too heavy.
pub fn postage(bags: &[Vec<u32>], limit: u32) -> u32 {
    let mut total = 0;
    for bag in bags {
        if bag.is_empty() {
            continue;
        }
        for &grams in bag {
            if grams > limit {
                continue;
            }
            if grams > 10_000 {
                total += 24;
            } else if grams > 5_000 {
                total += 18;
            } else if grams > 3_000 {
                total += 14;
            } else if grams > 2_000 {
                total += 11;
            } else if grams > 1_000 {
                total += 8;
            } else if grams > 750 {
                total += 7;
            } else if grams > 500 {
                total += 6;
            } else if grams > 250 {
                total += 4;
            } else if grams > 100 {
                total += 3;
            } else if grams > 50 {
                total += 2;
            } else if grams > 20 {
                total += 1;
            }
        }
    }
    total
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

```rust
//! Price parcels.

/// Each price, after the weight above which it counts.
const PRICES: [(u32, u32); 11] = [
    (10_000, 24),
    (5_000, 18),
    (3_000, 14),
    (2_000, 11),
    (1_000, 8),
    (750, 7),
    (500, 6),
    (250, 4),
    (100, 3),
    (50, 2),
    (20, 1),
];

/// Add up the postage of parcels, without those that are too heavy.
pub fn postage(bags: &[Vec<u32>], limit: u32) -> u32 {
    let parcels = bags.iter().flatten().filter(|&&grams| grams <= limit);
    parcels.map(|&grams| price(grams)).sum()
}

fn price(grams: u32) -> u32 {
    let found = PRICES.iter().find(|&&(above, _)| grams > above);
    found.map_or(0, |&(_, price)| price)
}
```
