+++
title = "Don't let outsiders run code in a workflow"
tier = "core"
applies = [".github/**/*.yml", ".github/**/*.yaml"]

# What zizmor checks without a network or a stricter persona, apart from what the other rules name.
[[enforce]]
tool = "zizmor"
audits = [
    "adhoc-packages",
    "archived-uses",
    "artipacked",
    "bot-conditions",
    "cache-poisoning",
    "dangerous-checkout",
    "dangerous-triggers",
    "dependabot-cooldown",
    "dependabot-execution",
    "forbidden-uses",
    "github-app",
    "github-env",
    "hardcoded-container-credentials",
    "insecure-commands",
    "misfeature",
    "obfuscation",
    "overprovisioned-secrets",
    "secrets-inherit",
    "self-repository",
    "superfluous-actions",
    "template-injection",
    "typosquat-uses",
    "unredacted-secrets",
    "unsound-condition",
    "unsound-contains",
    "unsound-ternary",
    "use-trusted-publishing",
]
+++

Anyone can open a pull request, and GitHub pastes its title into a script as it
is. Pass such a value through `env`, where the shell treats it as text. A
checkout also leaves the token on disk for later steps, unless you turn that off.

## Bad

```yaml
name: Notes

on: pull_request

permissions: {}

jobs:
  notes:
    runs-on: ubuntu-latest
    steps:
      - run: echo "${{ github.event.pull_request.title }}"
```

```yaml
name: Notes

on: push

permissions: {}

jobs:
  notes:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1 # v7.0.1
```

## Good

```yaml
name: Notes

on: pull_request

permissions: {}

jobs:
  notes:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1 # v7.0.1
        with:
          persist-credentials: false
      - env:
          TITLE: ${{ github.event.pull_request.title }}
        run: echo "$TITLE"
```
