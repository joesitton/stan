+++
title = "Keep one kind of thing in a folder"
tier = "guideline"
applies = ["**"]

[[enforce]]
tool = "reviewer"
question = "Does every file in a folder match what the folder's name says it holds?"
+++

A folder's name tells a reader what is in it, and what isn't. One file of
another kind makes every other name less certain.

## Bad

```text
languages/
  go.py
  python.py
  walk_files.py
```

## Good

```text
files.py
languages/
  go.py
  python.py
```
