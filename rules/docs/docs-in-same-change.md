+++
title = "Update the docs in the change that makes them wrong"
tier = "core"
applies = ["**"]

[[enforce]]
tool = "reviewer"
question = "Does a change to behavior, commands or settings also update the pages that describe them?"
+++

A page that was right last month costs more time than no page. Whoever changes the
behavior also knows best what to write.

## Bad

```text
feat: rename notes list to notes show

  src/commands.py
```

## Good

```text
feat: rename notes list to notes show

  README.md
  src/commands.py
```
