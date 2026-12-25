+++
title = "Find every error before the first write"
tier = "core"
applies = ["**/*.py", "**/*.ts", "**/*.tsx", "**/*.mts", "**/*.cts", "**/*.go", "**/*.rs"]

[[enforce]]
tool = "reviewer"
question = "Does a command work out everything it will write before it writes the first file?"
+++

A run that stops halfway leaves files that don't belong together, and nobody knows
which ones are new.

## Bad

```console
$ notes export
Wrote a.html
Wrote b.html
c.txt: not a note
```

## Good

```console
$ notes export
c.txt: not a note
Nothing was written.
```
