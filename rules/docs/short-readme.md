+++
title = "Keep the README to what a reader needs"
tier = "core"
applies = ["**/README.md"]

[[enforce]]
tool = "reviewer"
question = "Does the README only hold what a reader needs to use this, without background or lists of what is missing?"
+++

A reader wants to know what this is, how to install it and which commands to run.
Leave out what they already know, such as what a linter is, and what the project
doesn't do.

## Bad

```markdown
# Notes

Taking notes is as old as writing itself. Many tools exist for it today.

## Not supported

- Windows
- Pictures
```

## Good

```markdown
# Notes

Keep notes in plain text files.

- `notes add "Buy milk"` adds a note
- `notes list` shows all of them
```
