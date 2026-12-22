---
$type: journeys/journey/v1
title: A reader removes a book and no longer sees it in the list
job: When I give a book away, I want to remove it from my shelf, so the list shows only what I own.
actor: reader at a terminal
surface: cli
entry: shelf books remove
changes: writes
covers:
  commands: [shelf books remove, shelf books list]
---

A reader gave a book away.

## Before

- Add a book named `journey-{run}`.

## Steps

### 1. Remove the book

```console
$ shelf books remove {book} --yes
? 0
```

### 2. List the books

```console
$ shelf books list --json
? 0
```

- json: every /data/*/id != "{book}"

## After

- Nothing to undo.
