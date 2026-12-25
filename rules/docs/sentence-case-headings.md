+++
title = "Write headings like sentences"
tier = "guideline"
applies = ["**/*.md"]

[[enforce]]
tool = "reviewer"
question = "Do headings have capitals only in the first word and in names?"
+++

It is easier to read, and nobody has to remember which words get a capital.

## Bad

```markdown
## How To Install Notes On A Mac
```

## Good

```markdown
## How to install Notes on a Mac
```
