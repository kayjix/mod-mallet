# 0108 Feature books describe the app; decision records are for architecture

- Status: accepted
- Date: 2026-11-28
- Changes: [ADR 0001](0001-record-architecture-decisions.md) (what gets a
  record), and how this log is read

## Context

ADR 0001 asked for a record for every decision that shapes the
architecture. In practice, from about ADR 0022 on, nearly every change of a
feature got a record of its own: a page, a button, a threshold, a fix of a
regression. By November 2026 there were over a hundred, and later records
changed earlier ones again and again (ADR 0040 alone was changed by four).
To learn how the map collisions or the 3D toolbar work today, a reader had
to follow chains of "changed by" through a dozen records and guess which
sentence still held. Agents working in parallel took the same numbers twice.

## Decision

1. **Feature books** in `docs/src/features/` describe how each part of the
   app works now: what it is for, how it behaves, what the user sees, its
   rules and limits, what is open, and a short history with links to the
   records. They are kept current: a change to a feature updates its book
   in the same commit.
2. **Decision records** are written only for decisions that shape the
   architecture or are expensive to reverse: a crate boundary, a contract
   other programs rely on, a kind of file Mod Mallet writes, a new
   dependency with consequences, a change of a non-goal, a rule every part
   must follow. A new page, a control, a threshold or a fix goes into the
   feature book, not into a record.
3. **The records up to 0107 stay as they are**, as the log of why things
   were decided at the time. Each names the feature book that now describes
   its subject; the index groups them by book. They are not edited to
   follow later changes.
4. When a book and an older record disagree, the book describes the app as
   it is; the book's history says what changed.

## Consequences

- A reader starts with one book per feature instead of a chain of records.
- Fewer records, each about something that matters for years.
- Keeping a book current is part of every feature change and of review.
- The history of a feature is told once, in its book, instead of in
  "changed by" lines spread over many records.
