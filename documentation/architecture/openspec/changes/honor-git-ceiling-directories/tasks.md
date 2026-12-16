## 1. Ceiling passthrough

- [x] 1.1 In `run_git_status`, after the `GIT_*` blast and the `GIT_CONFIG_NOSYSTEM` set, re-apply the live `GIT_CEILING_DIRECTORIES` value verbatim when present; update the scrub-site comment to record the passthrough, its narrowing-only rationale, and the revisit condition for any further passthrough candidates.

## 2. Contract tests (controlled Git oracle)

- [x] 2.1 Pin oracle parity across the ceiling matrix from a nested start (`outer/repo/child/deep` shape): ceiling above root finds the repo; ceiling at root refuses (absence); intermediate ceiling refuses; ceiling equal to start finds the repo; start at root with ceiling at root finds it. Oracle = direct Git under the same scrub/config policy (`GIT_*` scrubbed, `GIT_CONFIG_NOSYSTEM=1`, explicit cwd) with only the ceiling added — never ambient Git wholesale.
- [x] 2.2 Pin linked-worktree cases: start at worktree root under ceiling=root resolves; nested start under ceiling=root is absent; ceiling above the worktree root resolves from nested starts.
- [x] 2.3 Pin submodule ascent order: start at the submodule directory returns `UnsupportedTopology` under a ceiling; start below it with ceiling at the submodule root reports genuine absence.
- [x] 2.4 Pin that all other hostile `GIT_*` variables remain scrubbed in the same spawn (existing poison controls stay green), an unset ceiling stays unset in the child, and snapshot-carried ceiling values (supplied `Environment`) never reach the subprocess.
- [x] 2.5 Exercise ceiling tests in child processes with fixture-owned environments, never mutating the runner's process environment.

## 3. Verification

- [x] 3.1 Run `cargo nextest run --locked`, `cargo clippy --locked --all-targets -- -D warnings`, and `openspec validate --all --strict` green on the implementation tree.
