+++
title = "Use unknown and check the value, instead of any"
tier = "core"
applies = ["**/*.ts", "**/*.tsx", "**/*.mts", "**/*.cts"]

[[enforce]]
tool = "biome"
rules = ["suspicious/noExplicitAny"]
+++

`any` turns the type checks off for a value and for everything made from it.
With `unknown`, the compiler asks for a check before the value is used.

## Bad

```typescript
// Read names.

export function name(text: string): string {
  const value: any = JSON.parse(text)
  return value
}
```

## Good

```typescript
// Read names.

export function name(text: string): string {
  const value: unknown = JSON.parse(text)
  if (typeof value !== "string") {
    throw new TypeError(`not a name: ${text}`)
  }
  return value
}
```
