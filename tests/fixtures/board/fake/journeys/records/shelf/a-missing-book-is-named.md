---
$type: journeys/journey/v1
title: A reader who asks for a book that is not there is told which id was missing
job: When I mistype a book's id, I want to be told which id was missing, so I can try again with the right one.
actor: reader at a terminal
surface: cli
entry: shelf books list
changes: reads
covers:
  commands: [shelf books list, shelf books show]
---

A reader copies an id by hand and gets one digit wrong.

## Steps

use: /journeys/shelf/steps/find-a-book.md word=garden

### 3. Show the book

```console
$ shelf books show {book}
? 0
```

### 4. Show a book that does not exist

```console
$ shelf books show 999999
? 1
```

- expect: The failure names the id 999999 and says how to list the books.
