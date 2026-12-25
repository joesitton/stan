+++
title = "Find a broken workflow before GitHub does"
tier = "core"
applies = [".github/workflows/*.yml", ".github/workflows/*.yaml"]

[[enforce]]
tool = "actionlint"
+++

GitHub only reports a mistake once the workflow runs, and a release workflow may
not run for weeks. A wrong name often isn't reported at all: it is just empty.

## Bad

```yaml
name: Notes

on: push

permissions: {}

jobs:
  notes:
    runs-on: ubuntu-latest
    needs: tests
    steps:
      - run: echo "Notes"
```

## Good

```yaml
name: Notes

on: push

permissions: {}

jobs:
  tests:
    runs-on: ubuntu-latest
    steps:
      - run: echo "Tests"
  notes:
    runs-on: ubuntu-latest
    needs: tests
    steps:
      - run: echo "Notes"
```
