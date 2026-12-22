---
$type: journeys/steps/v1
title: A reader finds a book on the shelf by a word of its title
params: [word]
---

## Steps

### 1. List the books on the shelf

```console
$ shelf books list --json
? 0
```

- json: /schema = "shelf/books-list/v1"

### 2. Find the book by a word of its title

```console
$ shelf books list --json --title {word}
? 0
```

- keep: book = /data/0/id
