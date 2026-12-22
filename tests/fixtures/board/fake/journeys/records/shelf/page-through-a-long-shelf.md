---
$type: journeys/journey/v1
title: A reader pages through a shelf of more books than one page holds
job: When my shelf holds many books, I want to page through them, so I can see every book.
actor: reader at a terminal
surface: cli
entry: shelf books list
changes: reads
covers:
  commands: [shelf books list]
---

A reader with a long shelf wants to see every book.

## Steps

use: /journeys/shelf/steps/find-a-book.md word=river

### 3. Read the next page

```console
$ shelf books list --json --page 2
? 0
```
