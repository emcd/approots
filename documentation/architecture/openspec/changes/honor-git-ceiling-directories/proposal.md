## Why

Git discovery scrubs every `GIT_*` variable from the child environment (blast-by-prefix), including `GIT_CEILING_DIRECTORIES` — the variable by which callers bound Git's upward repository search. Scrubbing it makes discovery diverge from Git's own algorithm: invoked below a caller-set ceiling, Git reports no repository, while approots ascends past the ceiling and binds an ancestor checkout Git refused. The ceiling only narrows the search (fail toward absence), so it is the safe direction to honor; the blast exists to stop redirection (`GIT_DIR`, `GIT_WORK_TREE`, …), and a ceiling cannot redirect.

## What Changes

- `GIT_CEILING_DIRECTORIES` joins the deliberate passthrough set: after the prefix blast, the spawn re-applies the live process value when present (set-after-blast, the same ordering `GIT_CONFIG_NOSYSTEM=1` uses), so Git's upward `.git` search follows its own ceiling algorithm exactly as a direct `git` invocation would: the start directory itself is always checked, then ascent stops *before entering* any ceiling-listed ancestor (a ceiling at the repository root therefore hides it from deeper starts, a ceiling above the root has no effect, and a ceiling equal to the start directory does not stop the ascent above it).
- Everything else about hardening is unchanged: all other `GIT_*` variables (including `GIT_DISCOVERY_ACROSS_FILESYSTEM`, decided separately and out of scope here) remain scrubbed; missing Git, bare repositories, absorbed submodules, and failed commands keep their typed outcomes. A ceiling-forced absence is genuine absence (`NotRepository` → `Ok(None)`), never an error.
- Linked worktrees follow the same oracle: from the worktree root itself the `.git` file is found (start always checked); from a nested start with the ceiling at the worktree root, absence results; with the ceiling above the root, discovery proceeds normally. Absorbed-submodule layouts remain `UnsupportedTopology` whenever the ascent reaches the submodule `.git` file; a ceiling that stops the ascent before it yields genuine absence instead — whichever the ascent order reaches first, matching Git.
- The scrub-site comment records the passthrough and its revisit condition. No public API change; no new dependencies.

## Capabilities

### New Capabilities

- None.

### Modified Capabilities

- `git-discovery`: prefix scrubbing gains one documented narrowing-only passthrough (`GIT_CEILING_DIRECTORIES`); ceiling-bounded absence is genuine absence.

## Impact

- `src/git.rs`: spawn-env construction in `run_git_status` (blast, then deliberate ceiling re-application) and its explanatory comment.
- `tests/`: ceiling-oracle parity tests comparing approots discovery against direct Git run under the same scrub/config policy except the ceiling (ceiling above/at/below root, ceiling equal to start, linked-worktree root-vs-nested starts, submodule ascent order, hostile ceiling values such as relative/empty entries behaving as Git behaves).
- Consumers: discovery now matches `git rev-parse` semantics under a caller-set ceiling; consumers setting no ceiling see no change.
