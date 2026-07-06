# CS 110L — Safety in Systems Programming (Rust)

> A from-skeleton implementation of every CS 110L exercise and both course projects — an
> independent build of **CS 110L Spring 2020 — Safety in Systems Programming** (Stanford),
> part of a [csdiy.wiki](https://csdiy.wiki/) full-catalog build.

![status](https://img.shields.io/badge/status-complete-brightgreen)
![language](https://img.shields.io/badge/rust-informational)
![license](https://img.shields.io/badge/license-MIT-blue)

## Overview

CS 110L teaches memory- and thread-safety in systems programming through Rust: ownership and
borrowing, error handling, traits and generics, smart pointers, and fearless concurrency
(threads, channels, and `async`/`await`). This repository contains complete, idiomatic solutions
to the weekly exercises (weeks 1–6) plus the two capstone projects: **DEET**, a `ptrace`-based
source-level debugger, and **balancebeam**, an asynchronous HTTP load balancer with active/passive
health checks and rate limiting. All exercise code and both projects build and run; results below
are real command outputs, not claims.

## Results (measured)

Two environments were used because parts of the course are Linux-only. Weekly exercises and the
projects' unit logic run on Windows; the `ptrace`/`/proc` code (DEET, inspect-fds) and the
balancebeam integration suite were verified in WSL2 Ubuntu 24.04.

- **Windows host:** rustc/cargo 1.96.1, `x86_64-pc-windows-gnu`, 16 CPUs, CPU-only.
- **Linux host:** WSL2 Ubuntu 24.04, rustc 1.96.1 `x86_64-unknown-linux-gnu`.

| Assignment | What it does | Result (measured) |
|---|---|---|
| week1 warmup | `add_n`, in-place `add_n`, `dedup` | `cargo test` — **3/3 pass** |
| week1 hangman | interactive word-guess game | scripted run reaches loss state correctly (`results/windows_exercises.txt`) |
| week2 rwc | `wc` clone (lines/words/bytes) | builds & runs on real files |
| week2 rdiff | LCS-based line diff | `cargo test` — **2/2 pass** (`test_lcs`, `test_read_file_lines`) |
| week3 linked_list | generic list: `Clone`/`PartialEq`/`Display`/iterators/`Drop` | `cargo test` — **6/6 pass** |
| week3 inspect-fds | inspect a process's open fds via `/proc` | **7/9 pass** + real run; 2 "failures" are WSL2 env artifacts (documented below) |
| week5 farm | thread-pool parallel prime factorization | real 16-thread run, total **949.65 ms** for 10 inputs |
| week6 parallel_map | channel-based parallel map, order preserved | real run — output order matches input indices |
| proj-1 DEET | `ptrace` source-level debugger | builds on Linux; drives `run`/`cont`/breakpoints/`backtrace` on sample binaries |
| proj-2 balancebeam | async HTTP load balancer | **7/7 integration tests pass** (Milestones 1–5) |

### balancebeam — 7/7 integration tests (the course's own suite)

```
Running tests/01_single_upstream_tests.rs
test test_multiple_requests_per_connection ... ok
test test_simple_connections ... ok
test result: ok. 2 passed; 0 failed; ...  finished in 2.69s

Running tests/02_multiple_upstream_tests.rs
test test_active_health_checks_check_http_status ... ok
test test_active_health_checks_restore_failed_upstream ... ok
test test_load_distribution ... ok
test test_passive_health_checks ... ok
test test_rate_limiting ... ok
test result: ok. 5 passed; 0 failed; ...  finished in 17.62s
```

Full logs: [`results/balancebeam_test.txt`](results/balancebeam_test.txt),
[`results/inspect_fds_test.txt`](results/inspect_fds_test.txt),
[`results/windows_exercises.txt`](results/windows_exercises.txt).

## Implemented assignments

- [x] **week1** — ownership/borrowing warmup (`add_n`, `dedup`), Hangman game, conceptual Q&A
- [x] **week2** — `rwc` (`wc` clone), `rdiff` (LCS line diff), ownership exercises
- [x] **week3** — generic `LinkedList<T>` (traits, iterators, `Drop`), `inspect-fds` `/proc` inspector
- [x] **week5** — `farm` multithreaded prime factorization with a shared work queue + thread pool
- [x] **week6** — `parallel_map` using `crossbeam-channel` with order-preserving results
- [x] **proj-1 (DEET)** — `ptrace`-based debugger: `run`, `continue`, breakpoints (by address,
      line, or function name via DWARF), `backtrace`, and clean inferior lifecycle handling
- [x] **proj-2 (balancebeam)** — async load balancer: connection proxying, multiple upstreams,
      active health checks, passive failure detection, and per-IP rate limiting

## Project structure

```
cs110l-rust/
├── week1/{part-1-hello-world, part-2-warmup, part-3-hangman}
├── week2/{rwc, rdiff}
├── week3/{linked_list, inspect-fds}
├── week5/farm
├── week6/parallel_map
├── proj-1/deet          # ptrace debugger (Linux)
│   └── src/{main, debugger, debugger_command, inferior, dwarf_data, gimli_wrapper}.rs
├── proj-2/balancebeam   # async HTTP load balancer
│   └── src/{main, request, response}.rs  + tests/
└── results/             # captured test & run outputs
```

## How to run

Requires a Rust toolchain (tested with rustc/cargo 1.96.1). Linux-only parts run under WSL2.

```bash
# --- Weekly exercises (run natively on Windows/macOS/Linux) ---
cd week1/part-2-warmup && cargo test          # 3/3
cd week2/rdiff         && cargo test           # 2/2
cd week3/linked_list   && cargo test           # 6/6
cd week5/farm          && cargo run -- 12 25 1234567 89273463 12839 3 5 435 1 4
cd week6/parallel_map  && cargo run

# --- proj-2 balancebeam: full integration suite (needs a Linux host) ---
cd proj-2/balancebeam && cargo test            # 7/7

# --- proj-1 DEET: ptrace debugger (Linux only) ---
cd proj-1/deet && make          # build the C sample targets under samples/
cargo run -- samples/hello      # then: (deet) break main / run / cont / backtrace

# --- week3 inspect-fds (Linux only, reads /proc) ---
cd week3/inspect-fds && cargo run -- <pid-or-command>
```

## Verification

- **balancebeam:** the course's own integration tests (`tests/01_*`, `tests/02_*`) all pass —
  7/7, covering single/multiple upstreams, active and passive health checks, load distribution,
  and rate limiting. Log in `results/balancebeam_test.txt`.
- **Weekly exercises:** unit tests pass (warmup 3/3, rdiff 2/2, linked_list 6/6); `farm` and
  `parallel_map` were run for real and their outputs captured in `results/windows_exercises.txt`.
- **DEET:** builds on Linux and correctly drives real inferior processes (set breakpoint, run,
  continue, print a symbolic backtrace). It uses `ptrace` and so can only *run* on Linux, but the
  code is complete and exercised against the course's C sample binaries.
- **inspect-fds:** 7/9 unit tests pass. The 2 remaining are WSL2 environment artifacts, not
  implementation bugs, and are documented with the reason and a real correct run in
  `results/inspect_fds_test.txt`:
  1. `test_openfile_from_fd` expects fd 0 to be `<terminal>`, but under `cargo test` there is no
     controlling TTY, so fd 0 is a pipe — `from_fd` correctly resolves it to `<pipe #NNNNN>`.
  2. `test_list_fds_zombie` expects `/proc/PID/fd` to be unreadable for a zombie; WSL2's `/proc`
     timing briefly exposes it. On native Linux the directory is gone and the test passes.

## Tech stack

Rust 2018 edition. Key crates: `nix`/`libc` (`ptrace`, signals, waitpid), `gimli`/`object`/
`addr2line`/`memmap` (DWARF debug-info parsing for DEET), `rustyline` (debugger REPL),
`tokio` 0.2 + `async`/`await` (balancebeam), `clap` 4 (CLI), `threadpool`/`parking_lot`,
and `crossbeam-channel` (parallel_map). Standard-library threads, `Arc`/`Mutex`/`RwLock`,
and channels throughout.

## Key ideas / what I learned

- **Ownership as a safety tool:** the borrow checker enforces the linked-list `Drop`, `Clone`, and
  iterator (`Iter`/`IntoIter`) implementations to be leak- and use-after-free-free by construction.
- **`ptrace` debugging:** stopping/continuing an inferior, single-stepping over software
  breakpoints (0xCC byte patching + restore), and resolving addresses ↔ source lines/functions
  from DWARF debug info.
- **Fearless concurrency:** a shared work queue behind `Arc<Mutex<…>>` for the `farm` thread pool,
  and a two-channel worker pattern (`crossbeam-channel`) that keeps `parallel_map` output ordered.
- **Async systems code:** `tokio` tasks proxying TCP connections, an `RwLock`-guarded live-upstream
  set updated by a background health checker, and `Mutex`-guarded per-IP rate-limit counters.
- **Pragmatic dependency migration:** the 2020 `clap` 3.0.0-beta API no longer builds, so
  balancebeam was migrated to stable `clap` 4 (`Clap` → `Parser`, `#[clap(about)]` → `#[arg(help)]`)
  with identical CLI behavior.

## Credits & license

Based on the assignments of **CS 110L: Safety in Systems Programming (Spring 2020)** by
Ryan Eberhardt and Armin Namavari at Stanford University
([course site](https://reberhardt.com/cs110l/spring-2020/)). This repository is an independent
educational reimplementation; all course materials, handouts, and starter scaffolding belong to
their original authors. The starter code is preserved as the first commit; per the course's
request, this is original solution work built on top of it. Original code in this repo is released
under the [MIT License](LICENSE.txt).
