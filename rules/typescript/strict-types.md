+++
title = "Check types as strictly as the compiler can"
tier = "core"
applies = ["**/*.ts", "**/*.tsx", "**/*.mts", "**/*.cts"]

# strict covers most of these. They are still named one by one, because a config that the repo extends can turn off one
# of them, and strict doesn't turn it on again.
[[enforce]]
tool = "tsc"

[enforce.options]
alwaysStrict = true
noCheck = false
noFallthroughCasesInSwitch = true
noImplicitAny = true
noImplicitOverride = true
noImplicitThis = true
noUncheckedIndexedAccess = true
strict = true
strictBindCallApply = true
strictBuiltinIteratorReturn = true
strictFunctionTypes = true
strictNullChecks = true
strictPropertyInitialization = true
useUnknownInCatchVariables = true
+++

The compiler then finds a missing value where the code reads it, not when a user
runs into it. `mise run typecheck` runs it. The settings are in
`tsconfig.stan.json`, and the repo's own `tsconfig.json` extends that file.
The command also fails when `tsc` skips one of the repo's files.
`tsc` doesn't read `stan.toml`, so generated code also goes in the `exclude` of
`tsconfig.json`. It still checks an excluded file that other code imports.

## Bad

```typescript
// Find names.

export function first(names: string[]): string {
  return names[0]
}
```

## Good

```typescript
// Find names.

export function first(names: string[]): string | undefined {
  return names[0]
}
```
