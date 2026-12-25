+++
title = "Give every job a time limit"
tier = "core"
applies = [".github/workflows/*.yml", ".github/workflows/*.yaml"]

[[enforce]]
tool = "reviewer"
question = "Does every job with steps set timeout-minutes, a little above the time it needs?"
+++

GitHub lets a job run for six hours before it stops it. A job that hangs then
costs money and blocks the ones behind it. A job that calls another workflow
can't have a limit, so the jobs in that workflow need one.

## Bad

```yaml
name: Notes

on: push

permissions: {}

jobs:
  notes:
    runs-on: ubuntu-latest
    steps:
      - run: echo "Notes"
```

## Good

```yaml
name: Notes

on: push

permissions: {}

jobs:
  notes:
    runs-on: ubuntu-latest
    timeout-minutes: 5
    steps:
      - run: echo "Notes"
```
