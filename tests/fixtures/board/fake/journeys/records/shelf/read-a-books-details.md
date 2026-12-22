---
$type: journeys/journey/v1
title: A reader finds a book and reads its details
job: When I remember part of a book's title, I want to find it and read its details, so I can tell whether it is the one I meant.
actor: reader at a terminal
surface: cli
entry: shelf books list
changes: reads
covers:
  commands: [shelf books list, shelf books show]
  files: [/repos/shelf/src/books.rs]
---

A reader remembers one word of a title.

## Steps

use: /journeys/shelf/steps/find-a-book.md word=garden

### 3. Show the book

```console
$ shelf books show {book}
? 0
```

- expect: The details name the book's title and its author.
