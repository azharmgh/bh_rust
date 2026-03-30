# Black Hat Rust - Learning Plan

## Phase 1: Foundations (Chapters 1-3)

### Chapter 1: Introduction
**Goal**: Set up Rust, understand offensive security landscape, build first program.

- [x] Install Rust toolchain (`rustup`, `cargo`, `clippy`, `rustfmt`)
- [x] Read: Types of attacks, kill chain phases, attacker profiles
- [x] Rust concepts: ownership, borrowing, `Result`, `match`, basic I/O
- [x] **Project**: Build a SHA-1 hash cracker
  - Parse CLI args with `std::env`
  - Read wordlist with `BufReader`
  - Hash and compare with `sha-1` crate
- [x] **Challenge**: Extend cracker to support MD5 and SHA-256

### Chapter 2: Multi-threaded Attack Surface Discovery
**Goal**: Learn concurrency fundamentals through building a scanner.

- [x] Read: Passive vs active recon, OSINT, subdomain enumeration
- [x] Rust concepts: `std::thread`, `Arc`, `Mutex`, error handling patterns
- [x] Understand `thiserror` (libraries) vs `anyhow` (binaries)
- [x] **Project**: Multi-threaded port scanner + subdomain enumerator
  - Query crt.sh for subdomains
  - Scan ports with threadpool
  - Combine results
- [x] **Challenge**: Add banner grabbing to the port scanner

### Chapter 3: Going Full Speed with Async
**Goal**: Understand async Rust and convert threaded code to async.

- [x] Read: Cooperative vs preemptive scheduling, Futures, runtimes
- [x] Rust concepts: `async`/`await`, `tokio` (spawn, channels, select)
- [x] Understand: `spawn_blocking`, `oneshot`, `mpsc`, `broadcast`, `watch`
- [x] **Project**: Port the scanner to async with tokio
- [x] **Challenge**: Add timeout handling and rate limiting

---

## Phase 2: Architecture & OSINT (Chapters 4-5)

### Chapter 4: Adding Modules with Trait Objects
**Goal**: Learn Rust's polymorphism and build a plugin architecture.

- [ ] Rust concepts: generics, traits, trait objects (`dyn`), `Box<dyn Trait>`
- [ ] Static vs dynamic dispatch (monomorphization)
- [ ] CLI parsing with `clap`, logging with `log` + `env_logger`
- [ ] Serialization with `serde`
- [ ] **Project**: Modular scanner with pluggable modules via trait objects
- [ ] **Challenge**: Write a custom scanner module that checks for open S3 buckets

### Chapter 5: Crawling the Web for OSINT
**Goal**: Build a production-grade web crawler framework.

- [ ] Read: OSINT methodology, Google dorks, Shodan, social media recon
- [ ] Rust concepts: associated types, `AtomicUsize`, `Barrier`, async traits
- [ ] **Project**: Generic crawler with the Spider trait
  - HTML spider (static sites)
  - JSON API spider
  - Headless browser spider (JS-rendered)
- [ ] **Challenge**: Crawl a local test site and extract all email addresses

---

## Phase 3: Vulnerability Research (Chapters 6-8)

### Chapter 6: Finding Vulnerabilities
**Goal**: Understand vulnerability classes and learn fuzzing.

- [ ] Read: CWE vs CVE, web vulns (SQLi, XSS, SSRF, CSRF), memory vulns
- [ ] Rust concepts: integer overflow behavior, `cargo-fuzz`, `arbitrary` crate
- [ ] **Project**: Build a fuzzing harness with cargo-fuzz
- [ ] **Challenge**: Fuzz a simple parser you write and find the planted bug

### Chapter 7: Exploit Development
**Goal**: Build reusable exploit tooling.

- [ ] Rust concepts: lib+bin crate structure, FFI with `libc`, unsafe blocks
- [ ] Read: exploit-db, responsible disclosure, weaponization
- [ ] **Project**: Exploit toolkit crate (both library and binary)
- [ ] **Challenge**: Write an exploit for a deliberately vulnerable local service

### Chapter 8: Writing Shellcodes in Rust
**Goal**: Understand low-level binary execution.

- [ ] Read: ELF sections, x86_64 basics, Rust compilation pipeline
- [ ] Rust concepts: `no_std`, inline assembly (`asm!`), linker scripts, never type (`!`)
- [ ] **Project**: Hello world shellcode + reverse TCP shellcode in Rust
- [ ] **Challenge**: Write a shellcode that reads `/etc/hostname` and prints it

---

## Phase 4: Offensive Tooling (Chapters 9-11)

### Chapter 9: Phishing with WebAssembly
**Goal**: Learn cargo workspaces and WebAssembly through a phishing platform.

- [ ] Read: Social engineering, phishing techniques, email spoofing
- [ ] Rust concepts: cargo workspaces, `serde` deserialization, WebAssembly
- [ ] **Project**: Phishing platform
  - Email sender (`lettre` + `tera` templates)
  - Credential capture page (`yew` + `wasm-pack`)
- [ ] **Challenge**: Add a dashboard that shows captured credentials in real-time

### Chapter 10: A Modern RAT
**Goal**: Build a complete command-and-control system.

- [ ] Read: RAT architecture, C&C channels, existing RATs
- [ ] Rust concepts: `warp` web framework, `sqlx` async DB, `dotenv`
- [ ] **Project**: Complete RAT system
  - Agent (polling HTTP client)
  - C&C server (warp + sqlx + PostgreSQL)
  - Client CLI
- [ ] **Challenge**: Add a file upload/download command to the RAT

### Chapter 11: End-to-End Encryption
**Goal**: Secure RAT communications with proper cryptography.

- [ ] Read: CIA triad, threat modeling, crypto primitives, Noise protocol
- [ ] Rust concepts: crypto crates, key generation, AEAD
- [ ] Key concepts: X25519 key exchange, XChaCha20-Poly1305, Ed25519 signatures
- [ ] **Project**: Add E2E encryption to the RAT
- [ ] **Challenge**: Implement key rotation between agent and server

---

## Phase 5: Deployment & Spreading (Chapters 12-13)

### Chapter 12: Going Multi-Platform
**Goal**: Cross-compile and add OS-specific persistence.

- [ ] Rust concepts: `#[cfg()]`, conditional compilation, `cross` tool
- [ ] Platform persistence: systemd (Linux), Registry (Windows), launchd (macOS)
- [ ] **Project**: Multi-platform RAT with persistence mechanisms
- [ ] **Challenge**: Add a `#[cfg(test)]` integration test for the persistence module

### Chapter 13: Turning the RAT into a Worm
**Goal**: Understand worm propagation (for defensive knowledge).

- [ ] Read: Worm spreading techniques, OPSEC, AV evasion concepts
- [ ] Rust concepts: `cargo vendor`, `fmt::Display`, string obfuscation
- [ ] **Project**: SSH-spreading worm module
- [ ] **Challenge**: Write detection rules (YARA/Sigma) for your own worm

---

## Chapter 14: Conclusion & Next Steps

- [ ] Review: Topics not covered (lifetimes, macros, embedded Rust)
- [ ] Read: Bug bounty strategies, monetizing tools, ethics
- [ ] **Final project**: Choose one:
  - SaaS scanner service
  - Custom bug bounty tool
  - Defensive monitoring tool using techniques learned

---

## Progress Tracking

| Phase | Chapters | Status |
|-------|----------|--------|
| 1 - Foundations | 1, 2, 3 | **Complete** |
| 2 - Architecture & OSINT | 4, 5 | Not started |
| 3 - Vulnerability Research | 6, 7, 8 | Not started |
| 4 - Offensive Tooling | 9, 10, 11 | Not started |
| 5 - Deployment & Spreading | 12, 13 | Not started |
| Conclusion | 14 | Not started |
