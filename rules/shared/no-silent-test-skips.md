+++
title = "Fail a test that can't run"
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
question = "Does a test that misses a tool say so, and does CI fail without that tool?"
+++

A test that quietly skips itself looks like one that passed. Fail with the name
of what is missing, so that someone installs it.

## Bad

```typescript
// Test how notes are converted.

import { expect, test } from "bun:test"

test("pandoc converts notes", () => {
  const pandoc = Bun.which("pandoc")
  if (pandoc === null) {
    return
  }
  expect(Bun.spawnSync([pandoc, "notes.md"]).exitCode).toBe(0)
})
```

## Good

```typescript
// Test how notes are converted.

import { expect, test } from "bun:test"

test("pandoc converts notes", () => {
  const pandoc = Bun.which("pandoc")
  if (pandoc === null) {
    throw new Error("this test needs pandoc, which isn't installed")
  }
  expect(Bun.spawnSync([pandoc, "notes.md"]).exitCode).toBe(0)
})
```
