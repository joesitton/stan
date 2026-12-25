+++
title = "Pin an action to a commit"
tier = "core"
applies = [".github/**/*.yml", ".github/**/*.yaml"]

[[enforce]]
tool = "zizmor"
audits = ["unpinned-images", "unpinned-tools", "unpinned-uses"]
+++

A tag can move to other code at any time, and that code then runs with the
repo's permissions. A commit can't change. Put the version in a comment behind
it, so that Dependabot can update both.

## Bad

```yaml
name: Notes

on: push

permissions: {}

jobs:
  notes:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v7
        with:
          persist-credentials: false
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
      - uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1 # v7.0.1
        with:
          persist-credentials: false
```
