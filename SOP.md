# Agent handoff and delivery SOP

**Commit each completed, verified change locally before reporting completion.**
Do this without waiting for a reminder unless the user asks to leave changes
uncommitted. Push only when the user authorizes it.

## 1. Check the starting state

- Run `git status --short --branch` and `git log -5 --oneline`. Inspect
  `git diff` and `git diff --cached` to identify existing work. Preserve
  unrelated edits and staged changes.
- Read [AGENTS.md](AGENTS.md), [README.md](README.md), [FEATURES.md](FEATURES.md)
  and the latest decisions in [MEMORY.md](MEMORY.md). Older entries describe
  past designs. Follow the user's latest corrections.

## 2. Implement and record the request

- Record the request and its status in `FEATURES.md`. Add regression tests
  for changed behavior, including relevant failure cases.
- Update `README.md` when controls, commands or user workflows change.
  Record decisions, checks, results and remaining limitations in `MEMORY.md`.

## 3. Verify the change

For Rust changes, run the following from the repository root. Fix failures
and rerun the affected checks. For documentation-only changes, check the
instructions, links and staged diff.

```sh
cargo fmt --check
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
```

For desktop releases, build the Linux and Windows x64 executables and
cross-compile the Windows tests. Use `--offline` when dependencies are cached.

```sh
cargo build --release --locked
cargo build --release --locked --target x86_64-pc-windows-gnu
cargo test --release --locked --target x86_64-pc-windows-gnu --no-run
```

Inspect affected UI states when possible. Distinguish headless tests,
offscreen previews, cross-compilation and native desktop verification.
Keep generated files under `target/` out of Git.

## 4. Commit and hand off

1. Stage only this task's files or hunks. Review `git diff --cached` and
   run `git diff --cached --check`. Keep unrelated staged work out of the commit.
2. Use a short imperative Conventional Commit, for example
   `git commit -m "fix: preserve the toolbar during settings transitions"`.
   If Git has no identity, use `git -c user.name=Codex -c user.email=codex@localhost commit`
   for that invocation.
3. Check `git log -1 --oneline` and `git status --short --branch`. Account for
   remaining changes without discarding anyone else's work.
4. Report the change, checks, commit hash and any outstanding work. For a
   Windows release, link `target/x86_64-pc-windows-gnu/release/todo-demo.exe`.
   If a check or commit is blocked, state what failed and what remains uncommitted.
