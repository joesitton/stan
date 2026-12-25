+++
title = "Start a commit message with its type"
tier = "core"
applies = []

[[enforce]]
tool = "committed"

[enforce.settings]
style = "conventional"
allowed_types = ["build", "chore", "ci", "deps", "docs", "feat", "fix", "perf", "refactor", "revert", "test"]
# This counts the type as well. committed only lets the last word run past it.
subject_length = 72
# The text below the subject can have any width.
line_length = 0
# These two can't tell a name such as README or a noun such as "test" from a mistake.
subject_capitalized = false
imperative_subject = false
# git commit --fixup writes these, for a rebase that removes them again.
no_fixup = false
+++

The type says what a change means for someone who uses the code, and tools read
it to write a changelog. Write the subject in lowercase, as an order: "add", not
"added". Keep it within 72 characters, with the type, because GitHub cuts off
the rest. A pull request's title follows the same form, because a squash merge
turns it into the commit.

## Bad

```text
Added notes
```

```text
feature: add notes
```

```text
feat: add notes.
```

```text
feat: add notes, sort them by date, and show the newest one first in the list of the day
```

## Good

```text
feat: add notes
```

```text
fix(list): show the newest note first
```

```text
feat!: drop notes without a date
```
