+++
title = "Test what the code does, not how it is written"
tier = "core"
applies = [
    "**/tests/**",
    "**/test/**",
    "**/tests.rs",
    "**/test_*.py",
    "**/*_test.py",
    "**/*_test.go",
    "**/*.test.ts",
    "**/*.test.tsx",
    "**/*.test.mts",
    "**/*.test.cts",
    "**/*.spec.ts",
    "**/*.spec.tsx",
    "**/*.spec.mts",
    "**/*.spec.cts",
    "**/*_test.ts",
    "**/*_test.tsx",
    "**/*_test.mts",
    "**/*_test.cts",
    "**/*_spec.ts",
    "**/*_spec.tsx",
    "**/*_spec.mts",
    "**/*_spec.cts",
]

[[enforce]]
tool = "reviewer"
question = "Do the tests run the code, rather than search its source text?"
+++

A test that looks for a line in the source passes when the line is wrong, and
fails when someone writes it better. Only check text that a user has to see.

## Bad

```typescript
// Test how names are shortened.

import { expect, test } from "bun:test"

test("a name becomes its first letter", async () => {
  const source = await Bun.file("src/names.ts").text()
  expect(source).toContain("name.charAt(0)")
})
```

## Good

```typescript
// Test how names are shortened.

import { expect, test } from "bun:test"
import { initial } from "./names"

test("a name becomes its first letter", () => {
  expect(initial("Ada")).toBe("A")
})
```
