# Feature books

A feature book says how one part of Mod Mallet works **now**: what it is for, how it behaves, what the user sees, its rules and limits, what is still open, and a short history of how it got here. It is the first place to read before changing that part, for people and for agents.

Decision records (`docs/src/adr/`) stay as the log of why things were decided at the time. They are not edited to follow later changes; the feature book is. When a feature book and an older decision record disagree, the feature book describes the app as it is.

## Template

Each book has these sections:

1. **What it is for** — the user's problem in two or three sentences, in the product's plain words.
2. **How it works now** — the behaviour as built, checked against the code, with the names used in the code where it helps (file or module, in backticks).
3. **What the user sees** — pages, panels, buttons and texts, in the order the user meets them.
4. **Rules and limits** — thresholds, what is refused and why, what is deliberately left out (see the vision's non-goals).
5. **Not tried yet, and open** — what has never run on a real setup, in the game or in a real mod manager, and known gaps.
6. **How it came to be** — a short timeline: first plan, what was added, what changed and why, each with its decision record.

## The books

  - [Scan, findings and knowledge](scan-and-findings.md)
  - [Overview, health and what is open](overview-and-tasks.md)
  - [Step by step](step-by-step.md)
  - [Map and the world in 3D](map-and-world-view.md)
  - [Map collisions](map-collisions.md)
  - [Working in the 3D views](3d-interaction.md)
  - [Decisions, patches and the plugins Mod Mallet writes](patches-and-written-plugins.md)
  - [Paths characters walk](paths.md)
  - [Asset collisions and the catalogue](assets-and-catalogue.md)
  - [Mod managers and actions](mod-managers-and-actions.md)
  - [Games](games.md)
  - [Versions, crashes, dependencies and the toolbox](versions-crashes-and-toolbox.md)
  - [The app around it](app-shell.md)
