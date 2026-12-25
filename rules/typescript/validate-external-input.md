+++
title = "Check a value from outside before giving it a type"
tier = "core"
applies = ["**/*.ts", "**/*.tsx", "**/*.mts", "**/*.cts"]

[[enforce]]
tool = "reviewer"
question = "Is every value from outside, such as JSON, a file or a request, checked before the code gives it a type?"
+++

`as` only tells the compiler what to believe. When the value is something else,
the code fails later and somewhere else.

## Bad

```typescript
// Load a note.

interface Note {
  text: string
}

export async function load(): Promise<Note> {
  const answer = await fetch("https://example.com/note")
  return (await answer.json()) as Note
}
```

## Good

```typescript
// Load a note.

interface Note {
  text: string
}

export async function load(): Promise<Note> {
  const answer = await fetch("https://example.com/note")
  const value: unknown = await answer.json()
  if (!isNote(value)) {
    throw new Error("the server didn't send a note")
  }
  return value
}

function isNote(value: unknown): value is Note {
  return typeof value === "object" && value !== null && "text" in value && typeof value.text === "string"
}
```
