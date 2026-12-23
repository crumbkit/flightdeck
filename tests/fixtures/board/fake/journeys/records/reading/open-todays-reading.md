---
$type: journeys/journey/v1
title: A reader opens the page and sees today's entries
job: When I start my day, I want to see today's entries first, so I can read them in order.
actor: reader in a browser
surface: web
entry: /
changes: reads
covers:
  files: [/repos/reading/web/src/Today.tsx]
---

A reader opens the reading page in the morning.

## Steps

### 1. Open the page

Open `{url:web}`.

- see: heading "Today"
- shot: today

### 2. Read the first entry

Press the first entry's title.

- see: heading "Entry"
- shot: entry

### 3. Go back to today's list

Press "← Today".

- see: heading "Today"
