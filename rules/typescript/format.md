+++
title = "Let Biome format the code and sort the imports"
tier = "core"
applies = ["**/*.ts", "**/*.tsx", "**/*.mts", "**/*.cts"]

[[enforce]]
tool = "biome-format"
+++

One tool decides the layout, so nobody has to discuss it in review.
`mise run format` fixes all of it.

## Bad

```typescript
// Read the start of a text.

import { env } from "node:process"
import { EOL } from "node:os"

export function start(text: string): string[] {
  const limit = Number( env.LIMIT ?? '100' );
  return text.split(EOL).slice(0, limit)
}
```

## Good

```typescript
// Read the start of a text.

import { EOL } from "node:os"
import { env } from "node:process"

export function start(text: string): string[] {
  const limit = Number(env.LIMIT ?? "100")
  return text.split(EOL).slice(0, limit)
}
```
