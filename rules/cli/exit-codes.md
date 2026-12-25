+++
title = "Give a failure and a wrong call their own exit codes"
tier = "core"
applies = ["**/*.py", "**/*.ts", "**/*.tsx", "**/*.mts", "**/*.cts", "**/*.go", "**/*.rs"]

[[enforce]]
tool = "reviewer"
question = "Does each command exit with 0 when it worked, 1 when it failed, and 2 on a wrong option or setting?"
+++

A script can then tell a failure from a mistake in how it called the command.
For a command that checks something, finding a problem also counts as a failure.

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
