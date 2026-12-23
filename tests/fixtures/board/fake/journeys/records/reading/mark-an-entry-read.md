---
$type: journeys/journey/v1
title: A reader marks an entry read and it leaves today's list
job: When I finish an entry, I want to mark it read, so today's list shows only what is left.
actor: reader in a browser
surface: web
entry: /
changes: writes
covers:
  files: [/repos/reading/web/src/Today.tsx]
---

A reader finishes an entry.

## Steps

### 1. Open the page

Open `{url:web}`.

- see: heading "Today"
- shot: today-before

### 2. Mark the first entry read

Press "Mark read" on the first entry.

- see: text "1 entry left"
- shot: today-after
