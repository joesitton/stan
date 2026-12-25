+++
title = "Turn free text into checked values, not keyword matches"
tier = "core"
applies = ["**/*.py", "**/*.ts", "**/*.tsx", "**/*.mts", "**/*.cts", "**/*.go", "**/*.rs"]

[[enforce]]
tool = "reviewer"
question = "Is text that people write freely turned into typed, checked values, instead of searched for keywords?"
+++

People say the same thing in many ways, and "no refund, please" also contains
"refund". Ask a model for one of the values you know, and check its answer.
Searching for exact text and parsing a fixed format are fine.

## Bad

```typescript
// Find out what a message is about.

export function wantsRefund(message: string): boolean {
  return message.toLowerCase().includes("refund")
}
```

## Good

```typescript
// Check what a model says a message is about.

const TOPICS = ["refund", "question", "other"] as const

type Topic = (typeof TOPICS)[number]

export function topic(answer: unknown): Topic {
  const known = TOPICS.find((name) => name === answer)
  if (known === undefined) {
    throw new Error(`not a topic: ${String(answer)}`)
  }
  return known
}
```
