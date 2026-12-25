+++
title = "Exit with 0, 1 or 2"
tier = "core"
applies = ["**/*.py", "**/*.ts", "**/*.tsx", "**/*.mts", "**/*.cts", "**/*.go"]

[[enforce]]
tool = "reviewer"
question = "Does each command exit with 0 when all is well, 1 when it found something, and 2 on a wrong option or setting?"
+++

A script can then tell a finding from a mistake in how it called the command.

## Bad

```console
$ notes check --colour; echo $?
unknown option --colour
1
```

## Good

```console
$ notes check --colour; echo $?
unknown option --colour
2
```
