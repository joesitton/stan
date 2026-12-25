+++
title = "Offer results as JSON"
tier = "core"
applies = ["**/*.py", "**/*.ts", "**/*.tsx", "**/*.mts", "**/*.cts", "**/*.go", "**/*.rs"]

[[enforce]]
tool = "reviewer"
question = "Can a program get each result as JSON, with nothing else on standard output?"
+++

Programs and agents then don't have to read text that is made for people, and that
text can change freely.

## Bad

```console
$ notes list --json
Loading notes...
[{ "text": "Buy milk" }]
```

## Good

```console
$ notes list --json
[{ "text": "Buy milk" }]
```
