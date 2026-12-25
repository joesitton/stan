+++
title = "Give a workflow only the permissions it uses"
tier = "core"
applies = [".github/workflows/*.yml", ".github/workflows/*.yaml"]

[[enforce]]
tool = "zizmor"
audits = ["excessive-permissions"]

# zizmor lets this pass for a whole workflow when it has a single job.
[[enforce]]
tool = "git-grep"
regex = '^[^#]*write-all'
fix = "Name each permission that the job needs, such as: contents: read"
+++

Every step can use the workflow's token, also one that someone tampered with.
Start with few permissions or none, and give a job the ones it needs. Without
`permissions`, the repo's settings decide, and those often allow writing.

## Bad

```yaml
name: Notes

on: push

permissions: write-all

jobs:
  notes:
    runs-on: ubuntu-latest
    steps:
      - run: echo "Notes"
```

```yaml
name: Notes

on: push

permissions:
  write-all

jobs:
  notes:
    runs-on: ubuntu-latest
    steps:
      - run: echo "Notes"
```

```yaml
name: Notes

on: push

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
    permissions:
      contents: read
    steps:
      - run: echo "Notes"
```
