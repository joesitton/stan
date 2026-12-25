+++
title = "Avoid code that is probably a bug"
tier = "core"
applies = ["**/*.ts", "**/*.tsx", "**/*.mts", "**/*.cts"]

[[enforce]]
tool = "biome-recommended"
except = [
    # A loop such as while ((match = next())) is clear enough.
    "suspicious/noAssignInExpressions",
    # The ! says that a value is there, where the compiler can't know it.
    "style/noNonNullAssertion",
    # typescript/no-explicit-any owns it.
    "suspicious/noExplicitAny",
]

# Nobody uses what a forEach callback returns, so returning something there does no harm.
[[enforce]]
tool = "biome"
rules = ["suspicious/useIterableCallbackReturn"]
options = { checkForEach = false }
+++

Biome recommends these rules because the code they report rarely does what it
seems to do. `==` is an example: it converts its operands before it compares
them, so `"" == 0` is true.

## Bad

```typescript
// Compare prices.

export function isFree(price: number | string): boolean {
  return price == 0
}
```

```typescript
// Clean notes.

export function clean(notes: string[]): unknown[] {
  return notes.map((note) => {
    note.trim()
  })
}
```

## Good

```typescript
// Compare prices.

export function isFree(price: number | string): boolean {
  return Number(price) === 0
}
```

```typescript
// Collect names.

export function unique(names: string[]): Set<string> {
  const seen = new Set<string>()
  names.forEach((name) => seen.add(name))
  return seen
}
```
