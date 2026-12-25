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

## Good

```typescript
// Compare prices.

export function isFree(price: number | string): boolean {
  return Number(price) === 0
}
```
