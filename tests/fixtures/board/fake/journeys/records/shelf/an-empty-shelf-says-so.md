---
$type: journeys/journey/v1
title: A reader with an empty shelf is told that it holds no book
job: When my shelf is new, I want to be told that it is empty, so I know the command worked.
actor: reader at a terminal
surface: cli
entry: shelf books list
changes: reads
covers:
  commands: [shelf books list]
---

A reader runs the tool for the first time.

## Steps

### 1. List the books of an empty shelf

```console
$ shelf books list
? 0
the shelf holds no book
```
