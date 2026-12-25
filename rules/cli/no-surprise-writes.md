+++
title = "Change files only after a flag or a yes"
tier = "core"
applies = ["**/*.py", "**/*.ts", "**/*.tsx", "**/*.mts", "**/*.cts", "**/*.go", "**/*.rs"]

[[enforce]]
tool = "reviewer"
question = "Does a command only change or delete files after a flag or a yes that asks for it?"
+++

People try a command to see what it does. That has to be safe.

## Bad

```console
$ notes clean
Deleted 12 notes.
```

## Good

```console
$ notes clean
12 notes are older than a year. To delete them, run notes clean --yes
```
