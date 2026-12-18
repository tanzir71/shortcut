# Rules for this repo

Read `HANDOVER.md` once, then build phase by phase. It already contains the research, the design values and Nabbit's lessons.

- Commit and push straight to `main`, one commit per phase. No branches, no pull requests.
- No GitHub Actions: never create `.github/workflows`, never dispatch a workflow.
- Checks per phase: `cargo check`, then `cargo test` (the unit tests named in HANDOVER section 9, nothing more). For UI, look at it once against the matching PNG in `handover/design`.
- Do not build test harnesses, screenshot suites, evidence folders, progress logs, linters, audits or benchmarks. Nabbit did; this repo does not.
- Do not open the HyperMouse repository (GPL-3.0). Section 7 describes the behaviour to build.
- Do not read Nabbit's `PROGRESS.md`, its handoff files or its `progress/` folder. They are very large and section 3 has what matters.
- Stuck for more than three attempts on one thing: take the fallback given in the section, note it in the commit message, move on.
- No italics in any UI. Copy text exactly from the PNGs and this file.
