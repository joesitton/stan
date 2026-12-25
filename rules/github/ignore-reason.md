+++
title = "Give the reason when you silence zizmor"
tier = "core"
applies = [".github/**/*.yml", ".github/**/*.yaml", "**/action.yml", "**/action.yaml"]

[[enforce]]
tool = "git-grep"
regex = 'zizmor: *ignore\[[^]]*\][[:space:]]*$'
fix = "Say why after the brackets, such as: zizmor: ignore[unpinned-uses] released together with this repo"
+++

A comment that silences a tool should say why the workflow is right. Without
that, nobody can tell whether it is still needed.

## Bad

```yaml
name: Notes

on: push

permissions: {}

jobs:
  notes:
    runs-on: ubuntu-latest
    steps:
      - uses: example/notes@v5 # zizmor: ignore[unpinned-uses]
```

## Good

```yaml
name: Notes

on: push

permissions: {}

jobs:
  notes:
    runs-on: ubuntu-latest
    steps:
      - uses: example/notes@v5 # zizmor: ignore[unpinned-uses] released together with this repo
```
