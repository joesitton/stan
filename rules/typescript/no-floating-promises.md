+++
title = "Wait for every promise"
tier = "core"
applies = ["**/*.ts", "**/*.tsx", "**/*.mts", "**/*.cts"]

[[enforce]]
tool = "biome"
rules = ["nursery/noFloatingPromises", "nursery/noMisusedPromises"]

# Biome misses both of these.
[[enforce]]
tool = "reviewer"
question = "Does the code wait for promises from node:fs/promises, and for those that a timer starts?"
+++

When nothing waits for a promise, nobody notices that it failed, and the code
after it runs too early. `forEach` and `filter` don't wait for an async function
either. When a promise may be missing, compare it with `null` or `undefined`,
because Biome reports every condition that is only a promise.

## Bad

```typescript
// Save notes.

export function save(text: string): void {
  send(text)
}

async function send(text: string): Promise<void> {
  const answer = await fetch("https://example.com/notes", { method: "POST", body: text })
  if (!answer.ok) {
    throw new Error(`not saved: ${answer.status}`)
  }
}
```

```typescript
// Send notes.

export function sendAll(notes: string[]): void {
  notes.forEach(async (note) => {
    await fetch("https://example.com/notes", { method: "POST", body: note })
  })
}
```

## Good

```typescript
// Save notes.

export async function save(text: string): Promise<string> {
  await send(text)
  return "saved"
}

async function send(text: string): Promise<void> {
  const answer = await fetch("https://example.com/notes", { method: "POST", body: text })
  if (!answer.ok) {
    throw new Error(`not saved: ${answer.status}`)
  }
}
```

```typescript
// Load the notes once.

let loading: Promise<string> | null = null

export function notes(): Promise<string> {
  if (loading === null) {
    loading = load()
  }
  return loading
}

async function load(): Promise<string> {
  const answer = await fetch("https://example.com/notes")
  return answer.text()
}
```
