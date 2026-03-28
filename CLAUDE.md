# Black Hat Rust - Learning Project

## Overview

This repository is a hands-on learning project following the book **"Black Hat Rust"** by Sylvain Kerkour. The goal is to learn Rust programming through offensive security projects — building tools like scanners, crawlers, exploits, RATs, and more — while simultaneously learning Claude Code workflows (skills, agents, slash commands).

## Learning Philosophy

- **Build to learn**: Every chapter produces working Rust code
- **Defense-informed**: Understand attacks to build better defenses
- **Incremental complexity**: Each chapter builds on previous concepts
- **Claude-assisted**: Use Claude skills and agents to accelerate learning

## Repository Structure

```
bh_rust/
├── CLAUDE.md                 # This file
├── LEARNING_PLAN.md          # Chapter-by-chapter learning plan
├── .claude/
│   ├── commands/             # Slash command skills
│   │   ├── explain.md        # /explain - Explain a Rust or security concept
│   │   ├── challenge.md      # /challenge - Get a coding challenge for current chapter
│   │   ├── review.md         # /review - Review code for security and Rust best practices
│   │   ├── next.md           # /next - Move to next chapter/section
│   │   └── recap.md          # /recap - Summarize what was learned
│   └── agents/               # Custom agents (future use)
├── ch01_introduction/        # SHA-1 hash cracker
├── ch02_scanner/             # Multi-threaded port scanner
├── ch03_async_scanner/       # Async scanner with tokio
├── ch04_modular_scanner/     # Scanner with trait objects
├── ch05_crawler/             # OSINT web crawler
├── ch06_vulnerabilities/     # Vulnerability finding & fuzzing
├── ch07_exploits/            # Exploit development toolkit
├── ch08_shellcodes/          # Shellcodes in Rust (no_std)
├── ch09_phishing/            # WebAssembly phishing (cargo workspaces)
├── ch10_rat/                 # Remote Access Tool (warp + sqlx)
├── ch11_encryption/          # E2E encryption (X25519 + XChaCha20)
├── ch12_multiplatform/       # Cross-compilation & persistence
└── ch13_worm/                # SSH-spreading worm module
```

## Key Rust Concepts by Chapter

| Chapter | Rust Concepts | Key Crates |
|---------|--------------|------------|
| 1 | Cargo, ownership, borrowing, Result, match | `sha-1` |
| 2 | Threads, Arc/Mutex, error handling | `thiserror`, `anyhow`, `threadpool` |
| 3 | async/await, Futures, tokio runtime | `tokio` |
| 4 | Generics, traits, trait objects, dyn dispatch | `clap`, `serde`, `log` |
| 5 | Associated types, atomic types, Barrier | `reqwest`, `tokio-stream` |
| 6 | Integer overflow, fuzzing, unsafe | `cargo-fuzz`, `arbitrary` |
| 7 | FFI, libc, lib+bin crate | `libc`, `goblin` |
| 8 | no_std, inline assembly, linker scripts | `mmap` |
| 9 | Cargo workspaces, serde, WebAssembly | `yew`, `wasm-pack`, `lettre`, `tera` |
| 10 | Async HTTP servers, SQL | `warp`, `sqlx`, `dotenv` |
| 11 | Crypto primitives, byte arrays | `ed25519_dalek`, `chacha20poly1305` |
| 12 | Conditional compilation, cfg attrs | `cross`, `winreg` |
| 13 | Vendoring, Display trait | `obfstr`, `litcrypt` |

## Conventions

- Each chapter directory is its own Cargo project (or workspace for ch09)
- Use `cargo clippy` and `cargo fmt` before committing
- All projects are for **educational/defensive purposes only**
- Test against local/controlled environments only

## Claude Code Slash Commands

- `/explain <concept>` — Deep-dive explanation of a Rust or security concept from the book
- `/challenge` — Get a hands-on coding challenge for the current chapter
- `/review` — Review your code for idiomatic Rust, security issues, and book alignment
- `/next` — Advance to the next section or chapter with guidance
- `/recap` — Summarize key takeaways from current chapter work
