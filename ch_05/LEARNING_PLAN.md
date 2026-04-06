# Chapter 5: Building a Modern OSINT Crawler

## What You'll Build

A **modular web crawler** with an actor-based architecture that can:

- Run pluggable **spiders** that know how to scrape specific websites
- Schedule and deduplicate URLs without busy-wait polling
- Process scraped items through swappable **processors** (print, SQLite, CSV)
- Crawl concurrently with natural backpressure via bounded channels
- Scrape both JSON APIs (GitHub) and HTML pages (CVE details)

## How This Differs from the Book

| Book's Design | Our Design |
|---------------|------------|
| `async_trait` crate for async trait methods | Native async traits (Rust 1.75+ / 2024 edition) |
| `Spider` trait owns both `scrape()` and `process()` | Separated `Spider` + `Processor` traits |
| Control loop polls with `sleep(5ms)` + capacity checks | Actor-style scheduler using `recv().await` (no polling) |
| `Barrier(3)` for shutdown coordination | Explicit `Shutdown` messages + channel close |
| `process()` just prints items | Pluggable processors: print, SQLite, CSV |
| `fantoccini` for headless Chrome | Skipped (adds complexity, not core to learning) |

Both produce the same crawling behavior. Ours is more idiomatic for modern Rust and teaches cleaner concurrency patterns.

---

## Rust Concepts You'll Learn

### 1. Async Traits (native, no crate needed)

Since Rust 1.75, you can write `async fn` directly in traits. The book uses the `async_trait` crate which heap-allocates a `Box<dyn Future>` on every call. We skip that entirely:

```rust
// Book: requires #[async_trait] macro on both trait and impl
#[async_trait]
pub trait Spider: Send + Sync {
    async fn scrape(&self, url: String) -> Result<..., Error>;
}

// Modern: just works, no macro, no heap allocation
pub trait Spider: Send + Sync {
    fn scrape(&self, url: String)
        -> impl Future<Output = Result<..., Error>> + Send;
}
```

**Why `impl Future` instead of `async fn` in trait?** Both work, but `impl Future<...> + Send` makes the `Send` bound explicit. When using `tokio::spawn`, the future must be `Send`. Using `impl Future<...> + Send` in the trait definition enforces this at the trait level, so implementors get clear compile errors if their future isn't `Send`.

You can also write `async fn scrape(...)` directly if you add `#[trait_variant::make(Send)]` or if all your usage doesn't cross spawn boundaries. For this project, the explicit form is clearer.

### 2. The Actor Pattern with `tokio::mpsc`

An **actor** is a task that:
1. Owns its state (no `Arc<Mutex<>>` needed)
2. Receives messages through a channel
3. Processes them one at a time
4. Can send messages to other actors

```rust
// The actor's "API" is an enum of messages
enum SchedulerMsg {
    FoundUrls { source: String, urls: Vec<String> },
    ScraperDone,
}

// The actor is a spawned task with a recv() loop
async fn scheduler_actor(mut inbox: mpsc::Receiver<SchedulerMsg>) {
    let mut visited = HashSet::new(); // state owned by actor, no Arc needed

    while let Some(msg) = inbox.recv().await {
        match msg {
            SchedulerMsg::FoundUrls { urls, .. } => { /* deduplicate, queue new */ }
            SchedulerMsg::ScraperDone => { /* track active count */ }
        }
    }
}
```

**Why not `Arc<Mutex<HashSet>>`?** Because the scheduler is the only thing that reads or writes `visited`. Putting it behind a mutex would add lock contention for no reason. The actor pattern gives you single-threaded access to state without any locking.

### 3. Associated Types vs Generics

The `Spider` trait uses an **associated type** for the item it produces:

```rust
pub trait Spider: Send + Sync {
    type Item: Send;
    // ...
}
```

**Associated type** means each spider has exactly ONE item type. You don't write `Spider<Item = Cve>` everywhere — the type is fixed per implementation:

```rust
impl Spider for CveSpider {
    type Item = Cve;  // CveSpider always produces Cve items
}
```

Compare with a **generic parameter** `trait Spider<T>` — that would mean a single type could implement `Spider<Cve>` AND `Spider<GitHubUser>`, which doesn't make sense for a spider.

**Rule of thumb:** Use associated types when there's a single natural choice per implementor. Use generics when the same type should work with multiple type parameters.

### Deep Dive: Associated Types

An **associated type** is a type placeholder defined inside a trait that each implementor fills in with a concrete type. Unlike generic parameters on the trait itself, the implementor chooses the type exactly once — it becomes part of that implementation's identity.

**Syntax:**

```rust
trait Spider {
    type Item;  // associated type — implementor decides what this is
    fn scrape(&self) -> Vec<Self::Item>;
}
```

Each impl block fills in `Item`:

```rust
struct GitHubSpider;
struct CveSpider;

impl Spider for GitHubSpider {
    type Item = GitHubUser;  // fixed: GitHubSpider always yields GitHubUser
    fn scrape(&self) -> Vec<Self::Item> { vec![] }
}

impl Spider for CveSpider {
    type Item = Cve;  // fixed: CveSpider always yields Cve
    fn scrape(&self) -> Vec<Self::Item> { vec![] }
}
```

**Why not use a generic parameter instead?**

You *could* write the trait with a generic:

```rust
trait Spider<T> {
    fn scrape(&self) -> Vec<T>;
}
```

But this means a single struct could implement `Spider<Cve>` AND `Spider<GitHubUser>` at the same time. That makes no sense for a crawler — a GitHub spider always produces GitHub users, period. Associated types enforce this one-to-one relationship.

It also makes call sites cleaner:

```rust
// With generic: callers must specify the type everywhere
fn run_crawler<S: Spider<Cve>>(s: S) { ... }

// With associated type: the type is already known from the impl
fn run_crawler<S: Spider>(s: S) { ... }
// S::Item is unambiguous — no need to repeat it
```

**When you need to constrain the associated type**, use a where clause or inline bound:

```rust
// Only accept spiders whose items can be serialized
fn save_to_db<S: Spider>(s: S)
where
    S::Item: serde::Serialize
{
    let items = s.scrape();
    for item in items {
        let json = serde_json::to_string(&item).unwrap();
        // save json...
    }
}
```

**Standard library examples:**

The `Iterator` trait is the most common example:

```rust
trait Iterator {
    type Item;  // each iterator yields exactly one type
    fn next(&mut self) -> Option<Self::Item>;
}

// Vec<String>::iter() yields &String — always
impl<'a> Iterator for std::slice::Iter<'a, String> {
    type Item = &'a String;
    fn next(&mut self) -> Option<Self::Item> { ... }
}
```

Other examples: `FromStr` has `type Err`, `Add` has `type Output`, `Future` has `type Output`.

**Rule of thumb:**
- **Associated type** → "each implementor has ONE natural choice" (iterator yields one type, spider produces one item type)
- **Generic parameter** → "the same type should work with MULTIPLE choices" (e.g., `From<T>` — a type can be constructed from many sources: `String` implements `From<&str>`, `From<Vec<u8>>`, etc.)

**In this project**, `Spider::Item` is an associated type because:
1. `GitHubSpider` always produces `GitHubUser` — never anything else
2. `CveSpider` always produces `Cve` — never anything else
3. The `Processor<T>` trait uses it: `Processor<S::Item>` — the processor type is derived from the spider's associated type, creating a type-safe pipeline from scrape to process

---

### 4. `AtomicUsize` and Lock-free Counting

We'll use atomics for tracking active scraper count — a counter that multiple tasks can increment/decrement without a mutex:

```rust
let active = Arc::new(AtomicUsize::new(0));

// In scraper task:
active.fetch_add(1, Ordering::SeqCst); // atomically increment
// ... do work ...
active.fetch_sub(1, Ordering::SeqCst); // atomically decrement
```

**`Ordering::SeqCst`** is the strongest memory ordering — all threads see atomic operations in the same order. It's the safest default. Weaker orderings (`Relaxed`, `Release/Acquire`) are faster but only safe in specific patterns. Use `SeqCst` unless you have a reason not to.

### 5. `tokio_stream` and `for_each_concurrent`

Converts a channel receiver into a stream that can process items concurrently:

```rust
use tokio_stream::wrappers::ReceiverStream;

ReceiverStream::new(receiver)
    .for_each_concurrent(concurrency_limit, |item| async {
        // process each item, up to N at a time
    })
    .await;
```

This is how both scrapers and processors run: a pool of concurrent workers pulling from a channel.

### 6. Trait Objects vs `impl Trait` for Processors

We'll use **generics** (static dispatch) for the processor in the crawler, not trait objects:

```rust
// Static dispatch — compiler generates specialized code per processor type
pub async fn run<S, P>(&self, spider: Arc<S>, processor: Arc<P>)
where
    S: Spider + 'static,
    P: Processor<S::Item> + 'static,
```

This is faster than `Arc<dyn Processor>` because the compiler can inline and optimize the specific processor's code. We use `Arc<dyn Spider>` in the book because spiders are chosen at runtime (CLI flag), but the processor is known at compile time.

---

## Architecture

```
                         ┌──────────────────────────┐
                         │     Scheduler Actor       │
                         │  (owns visited: HashSet)  │
                         │  recv().await — no poll   │
                         └─────┬──────────▲──────────┘
                   ScraperMsg  │          │ SchedulerMsg
                     ::Visit   │          │ ::FoundUrls / ::ScraperDone
                               ▼          │
                         ┌──────────────────────────┐
                         │    Scraper Workers (N)    │
                         │  for_each_concurrent      │
                         │  spider.scrape(url)       │
                         └─────────┬────────────────┘
                          items    │
                                   ▼
                         ┌──────────────────────────┐
                         │   Processor Workers (M)   │
                         │  for_each_concurrent      │
                         │  processor.process(item)  │
                         └─────────┬────────────────┘
                                   │
                                   ▼
                            (print / SQLite / CSV)
```

**Message flow:**
1. Scheduler sends `ScraperMsg::Visit(url)` to scraper channel
2. Scraper fetches URL, calls `spider.scrape()`, gets items + new URLs
3. Scraper sends items to processor channel
4. Scraper sends `SchedulerMsg::FoundUrls` back to scheduler
5. Scraper sends `SchedulerMsg::ScraperDone` to decrement active count
6. Scheduler deduplicates new URLs and queues unseen ones
7. When `active_scrapers == 0` and no pending URLs, scheduler sends `Shutdown`

---

## Prerequisites

- Completed chapters 1-4 (async/await, tokio, traits, closures)
- Understanding of `mpsc` channels from ch_04's pipeline

---

## Step-by-Step Implementation Plan

### Step 0: Set Up the Project

**Goal:** Create the ch_05 project with dependencies.

```bash
mkdir -p ch_05/crawler
cd ch_05/crawler
cargo init
```

**Cargo.toml dependencies:**

```toml
[package]
name = "crawler"
version = "0.1.0"
edition = "2024"

[dependencies]
tokio = { version = "1", features = ["full"] }
reqwest = { version = "0.13", default-features = false, features = ["json", "rustls"] }
thiserror = "2"
anyhow = "1"
log = "0.4"
env_logger = "0.11"
clap = { version = "4", features = ["cargo"] }
serde = { version = "1", features = ["derive"] }
serde_json = "1"
select = "0.6"
regex = "1"
futures = "0.3"
tokio-stream = "0.1"
url = "2"
rusqlite = { version = "0.34", features = ["bundled"] }
```

**File structure to create:**

```
ch_05/crawler/src/
├── main.rs
├── error.rs
├── crawler.rs
├── spiders/
│   ├── mod.rs
│   ├── github.rs
│   └── cvedetails.rs
└── processors/
    ├── mod.rs
    ├── print.rs
    └── sqlite.rs
```

```bash
mkdir -p src/spiders src/processors
touch src/error.rs src/crawler.rs
touch src/spiders/mod.rs src/spiders/github.rs src/spiders/cvedetails.rs
touch src/processors/mod.rs src/processors/print.rs src/processors/sqlite.rs
cargo build  # verify it compiles
```

**Checklist:**
- [ ] Project created with all dependencies
- [ ] All directories and empty files created
- [ ] `cargo build` passes

---

### Step 1: Define the Error Type

**Goal:** Set up error handling for the crawler.

**File:** `src/error.rs`

```rust
use thiserror::Error;

#[derive(Error, Debug)]
pub enum Error {
    #[error("Internal: {0}")]
    Internal(String),

    #[error("Invalid spider: {0}")]
    InvalidSpider(String),

    #[error("HTTP request failed: {0}")]
    Reqwest(#[from] reqwest::Error),
}
```

We only need three variants. The book also has `WebDriver` errors for headless Chrome — we skip that.

**Checklist:**
- [ ] Create `src/error.rs`
- [ ] Add `mod error; pub use error::Error;` in `main.rs`
- [ ] `cargo build` passes

---

### Step 2: Define the Spider and Processor Traits

**Goal:** Define the core abstractions that all spiders and processors implement.

**File:** `src/spiders/mod.rs`

```rust
use crate::Error;
use std::future::Future;

pub mod cvedetails;
pub mod github;

/// Result of scraping a single URL
pub struct ScrapeResult<T> {
    pub items: Vec<T>,
    pub urls: Vec<String>,
}

/// Defines how to crawl a specific website
pub trait Spider: Send + Sync {
    type Item: Send;

    fn name(&self) -> &str;
    fn start_urls(&self) -> Vec<String>;

    fn scrape(&self, url: String)
        -> impl Future<Output = Result<ScrapeResult<Self::Item>, Error>> + Send;
}
```

**Line-by-line breakdown of the Spider trait:**

**`pub trait Spider: Send + Sync`** — The supertraits `Send + Sync` mean any type implementing Spider must be safe to send between threads and share across threads via references. This is required because the crawler wraps the spider in `Arc<S>` and shares it across multiple tokio tasks (scraper workers). Without these bounds, `tokio::spawn` would refuse to compile.

**`type Item: Send`** — An associated type. Each spider declares what kind of data it produces. `GitHubSpider` sets `type Item = GitHubUser`, `CveSpider` sets `type Item = Cve`. The `: Send` bound ensures items can travel through `mpsc` channels to processor workers on other tasks. See the "Deep Dive: Associated Types" section above for why this is an associated type rather than a generic parameter.

**`fn name(&self) -> &str`** — Identifies the spider (e.g., `"github"`, `"cvedetails"`). Returns a borrowed `&str` instead of an owned `String` — the name is typically a string literal, so returning a reference avoids an unnecessary heap allocation on every call.

**`fn start_urls(&self) -> Vec<String>`** — The seed URLs where crawling begins. The scheduler feeds these into the scraper pipeline first. As scrape results come back with new URLs, the scheduler queues those too — but everything starts from these seeds.

**`fn scrape(&self, url: String) -> impl Future<Output = Result<ScrapeResult<Self::Item>, Error>> + Send`** — The core method. Given a URL, it fetches the page/API, parses the response, and returns a `ScrapeResult`:

- `ScrapeResult.items` — the data extracted from this page (users, CVEs, etc.)
- `ScrapeResult.urls` — new URLs discovered on this page (pagination links, follow links)

**Unpacking the return type layer by layer:**

```rust
-> impl Future<Output = Result<ScrapeResult<Self::Item>, Error>> + Send
```

Read it from the inside out:

**Layer 1: `ScrapeResult<Self::Item>`** — The actual data on success. A struct containing `items: Vec<Self::Item>` (scraped data) and `urls: Vec<String>` (discovered links). `Self::Item` resolves to the associated type — `GitHubUser` for `GitHubSpider`, `Cve` for `CveSpider`.

**Layer 2: `Result<ScrapeResult<Self::Item>, Error>`** — Wraps the success value in `Result` because scraping can fail (network timeout, invalid HTML, API rate limit). The caller can match on `Ok(result)` or `Err(e)` to handle both cases. `Error` is our custom error type from `src/error.rs`.

**Layer 3: `impl Future<Output = ...>`** — This is what makes the function async. Instead of returning the `Result` directly, it returns a **future** that *will eventually* produce that `Result`. This is exactly what `async fn` does under the hood — the compiler transforms an `async fn` into a function that returns `impl Future<Output = T>`. These two are equivalent:

```rust
// Explicit form (what we use in the trait)
fn scrape(&self, url: String)
    -> impl Future<Output = Result<ScrapeResult<Self::Item>, Error>> + Send;

// Sugared form (what you'd write in a normal function)
async fn scrape(&self, url: String)
    -> Result<ScrapeResult<Self::Item>, Error>;
```

Both return a future. The difference is only in the trait definition — the explicit form lets us add `+ Send`.

**Layer 4: `+ Send`** — A bound on the future itself (not the return value). It means the future can be moved to another thread. This is critical because `tokio::spawn` requires `Send` futures — it might run the task on any worker thread in its pool. Without `+ Send`:

```rust
// This compiles in the trait...
fn scrape(&self, url: String)
    -> impl Future<Output = Result<ScrapeResult<Self::Item>, Error>>;

// ...but this FAILS at the spawn site, with a confusing error
tokio::spawn(async move {
    let result = spider.scrape(url).await;  // ERROR: future is not Send
});
```

By putting `+ Send` on the trait, implementors are forced to produce `Send` futures. If an impl holds a non-`Send` type (like `Rc` or a raw pointer) across an `.await`, the error appears at the impl — right where the problem is — rather than at some distant `tokio::spawn` call.

**Why `impl` instead of `dyn`?**

`impl Future` is static dispatch — the compiler knows the exact future type at compile time and can inline/optimize it. `dyn Future` would require heap allocation (`Box<dyn Future>`) on every call, which is what the `async_trait` crate does. We avoid that overhead entirely.

**How the trait connects to the rest of the system:**

```
Spider::start_urls()  →  Scheduler queues seed URLs
                              ↓
Spider::scrape(url)   →  Returns ScrapeResult { items, urls }
                              ↓                    ↓
                     Processor<S::Item>      Scheduler queues new URLs
                     processes each item     (deduplicates via HashSet)
```

The associated type `S::Item` flows through the whole pipeline — the compiler verifies that the spider's output type matches the processor's input type. If you try to pair a `GitHubSpider` with a `Processor<Cve>`, you get a compile error, not a runtime crash.

**Key differences from the book:**
- No `async_trait` crate — native `impl Future` syntax
- `scrape()` returns `ScrapeResult<T>` instead of a raw tuple
- `name()` returns `&str` instead of `String` (avoids allocation)

**File:** `src/processors/mod.rs`

```rust
use crate::Error;
use std::future::Future;

pub mod print;
pub mod sqlite;

/// Defines how to handle scraped items (decoupled from Spider)
pub trait Processor<T: Send>: Send + Sync {
    fn process(&self, item: T)
        -> impl Future<Output = Result<(), Error>> + Send;
}
```

**Why a separate trait?** The book puts `process()` on `Spider`. That means changing from "print items" to "save to SQLite" requires modifying the spider. With a separate `Processor`, spiders only know how to scrape — processing is pluggable.

**Checklist:**
- [ ] Create `src/spiders/mod.rs` with `Spider` trait and `ScrapeResult`
- [ ] Create `src/processors/mod.rs` with `Processor` trait
- [ ] Add `mod spiders; mod processors;` to `main.rs`
- [ ] `cargo build` passes

---

### Step 3: Build the Print Processor

**Goal:** Create the simplest processor — just print items to stdout.

**File:** `src/processors/print.rs`

```rust
use std::fmt::Debug;
```

```
What to implement:
- Define PrintProcessor (unit struct, no fields)
- Implement Processor<T> for PrintProcessor where T: Send + Debug
- The process() method should println!("{:?}", item) and return Ok(())
```

This is your default processor during development. You'll add SQLite later.

**Checklist:**
- [ ] Create `src/processors/print.rs`
- [ ] Add `pub use print::PrintProcessor;` to `processors/mod.rs`
- [ ] `cargo build` passes

---

### Step 4: Define the Actor Messages

**Goal:** Define the message types that actors use to communicate.

**File:** `src/crawler.rs` (top of file)

```rust
use std::collections::HashSet;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::mpsc;
use tokio_stream::wrappers::ReceiverStream;
use futures::StreamExt;

use crate::spiders::Spider;
use crate::processors::Processor;
use crate::Error;
```

Define three message types as enums inside `crawler.rs`:

```
What to define:

1. SchedulerMsg — sent TO the scheduler:
   - FoundUrls { source: String, urls: Vec<String> }
     (scraper reports which URL it visited and what new URLs it found)
   - ScraperDone
     (scraper finished one URL, decrement active count)

2. ScraperMsg — sent TO scrapers:
   - Visit(String)
     (scheduler tells scraper to fetch this URL)
   - Shutdown
     (no more work, scraper should stop)

3. ProcessorMsg<T> — sent TO processors:
   - Process(T)
     (an item to process)
   - Shutdown
     (no more items, processor should stop)
```

These enums are the "API" of each actor. All communication happens through typed messages — no shared mutable state.

**Checklist:**
- [ ] Define `SchedulerMsg`, `ScraperMsg`, `ProcessorMsg<T>` enums
- [ ] `cargo build` passes

---

### Step 5: Build the Crawler Struct and Scheduler

**Goal:** Implement the `Crawler` struct and the scheduler actor.

**File:** `src/crawler.rs`

```
What to implement:

1. Crawler struct with three fields:
   - delay: Duration (pause between requests to be polite)
   - crawling_concurrency: usize
   - processing_concurrency: usize

2. Crawler::new() constructor

3. Crawler::run() method — the main entry point:
   - Signature: pub async fn run<S, P>(&self, spider: Arc<S>, processor: Arc<P>)
     where S: Spider + 'static, P: Processor<S::Item> + 'static
   - Create three bounded channels:
     a. scheduler_tx/rx: mpsc::channel(100) for SchedulerMsg
     b. scraper_tx/rx: mpsc::channel(concurrency * 400) for ScraperMsg
     c. processor_tx/rx: mpsc::channel(concurrency * 10) for ProcessorMsg<S::Item>
   - Spawn three tasks:
     a. Scheduler actor (Step 5, below)
     b. Scraper workers (Step 6)
     c. Processor workers (Step 7)
   - Seed start URLs: send SchedulerMsg::FoundUrls with spider.start_urls()
   - Await all three JoinHandles

4. Scheduler actor (private async fn or inline in run()):
   - Owns: visited: HashSet<String>, active_scrapers: usize
   - Loop: recv().await on scheduler_rx
   - On FoundUrls: for each url, if not in visited, insert + send ScraperMsg::Visit
     Also: active_scrapers += 1 for each new URL queued
   - On ScraperDone: active_scrapers -= 1
     If active_scrapers == 0, break the loop
   - After loop: drop(scraper_tx) to close the scraper channel
     (this causes the scraper stream to end naturally)
```

**The key insight:** The scheduler `recv().await` blocks until a message arrives — no `sleep(5ms)` polling. The task does zero work when there's nothing to do, and wakes instantly when a scraper reports results.

**Checklist:**
- [ ] Define `Crawler` struct with constructor
- [ ] Implement `run()` with channel creation and task spawning
- [ ] Implement scheduler actor logic
- [ ] `cargo build` passes

---

### Step 6: Build the Scraper Workers

**Goal:** Implement the scraper task that fetches URLs concurrently.

**File:** `src/crawler.rs` (private method on `Crawler` or standalone fn)

```
What to implement:

launch_scrapers() — spawns a tokio task that:

1. Wraps scraper_rx in ReceiverStream
2. Uses for_each_concurrent(concurrency, ...) to process ScraperMsg
3. For each ScraperMsg::Visit(url):
   a. Call spider.scrape(url.clone()).await
   b. On success: send each item as ProcessorMsg::Process(item) to processor_tx
   c. Send SchedulerMsg::FoundUrls { source: url, urls: new_urls } to scheduler_tx
   d. Send SchedulerMsg::ScraperDone to scheduler_tx
   e. sleep(delay) — politeness delay between requests
   f. On error: log::error!, still send ScraperDone so the count stays accurate
4. For ScraperMsg::Shutdown: do nothing (the stream handles this via channel close)
5. After the stream ends: drop(processor_tx) to signal processors that no more items are coming

Important: ScraperDone must be sent in ALL cases (success and error), otherwise
the scheduler's active count will never reach 0 and the crawler hangs.
```

**Pattern — `for_each_concurrent` with an enum stream:**

```rust
ReceiverStream::new(scraper_rx)
    .for_each_concurrent(concurrency, |msg| {
        let spider = spider.clone();
        let scheduler_tx = scheduler_tx.clone();
        let processor_tx = processor_tx.clone();
        async move {
            match msg {
                ScraperMsg::Visit(url) => {
                    // ... scrape, send results, send done
                }
                ScraperMsg::Shutdown => {} // stream close handles this
            }
        }
    })
    .await;
```

**Checklist:**
- [ ] Implement scraper worker task
- [ ] Sends items to processor channel
- [ ] Reports found URLs and done to scheduler
- [ ] Always sends `ScraperDone` (even on error)
- [ ] `cargo build` passes

---

### Step 7: Build the Processor Workers

**Goal:** Implement the processor task that handles scraped items concurrently.

**File:** `src/crawler.rs` (private method or standalone fn)

```
What to implement:

launch_processors() — spawns a tokio task that:

1. Wraps processor_rx in ReceiverStream
2. Uses for_each_concurrent(concurrency, ...) to process ProcessorMsg<T>
3. For each ProcessorMsg::Process(item):
   a. Call processor.process(item).await
   b. On error: log::error! (don't crash the whole processor)
4. For ProcessorMsg::Shutdown: no-op
5. The stream ends naturally when all processor_tx senders are dropped
```

This is simpler than the scraper — no messages to send back, just process items.

**Checklist:**
- [ ] Implement processor worker task
- [ ] Errors are logged but don't crash the worker
- [ ] `cargo build` passes

---

### Step 8: Wire Up main.rs with CLI

**Goal:** Create the CLI that lists spiders and runs the crawler.

**File:** `src/main.rs`

```
What to implement:

1. Use clap with two subcommands:
   - "spiders": list all available spider names
   - "run -s <spider>": run a specific spider

2. Set up env_logger with RUST_LOG=info,crawler=debug

3. Match on spider name:
   - "github" => create GitHubSpider (Step 9), PrintProcessor, run crawler
   - "cvedetails" => create CveSpider (Step 10), PrintProcessor, run crawler
   - _ => return Error::InvalidSpider

4. Crawler::new(Duration::from_millis(200), 2, 500)
   - 200ms delay between requests
   - 2 concurrent scrapers (be polite to APIs)
   - 500 concurrent processors (processing is cheap)
```

**Checklist:**
- [ ] CLI with `spiders` and `run -s <spider>` subcommands
- [ ] Spider selection with match
- [ ] `cargo build` passes
- [ ] `cargo run -- spiders` lists spider names
- [ ] `cargo run -- run -s unknown` returns error

---

### Step 9: Build the GitHub Spider

**Goal:** Spider that enumerates public members of a GitHub organization via the REST API.

**File:** `src/spiders/github.rs`

This is the simpler spider — it fetches JSON, no HTML parsing needed.

```
What to implement:

1. GitHubSpider struct:
   - http_client: reqwest::Client (with 6s timeout, Accept header, User-Agent)
   - page_regex: Regex for extracting page number from URL
   - expected_number_of_results: usize (100 — GitHub's max per page)

2. GitHubItem struct (derive Debug, Clone, Serialize, Deserialize):
   - login: String
   - id: u64
   - node_id: String
   - html_url: String
   - avatar_url: String

3. Implement Spider for GitHubSpider:
   - name(): "github"
   - start_urls(): vec!["https://api.github.com/orgs/google/public_members?per_page=100&page=1"]
   - scrape(url):
     a. GET the URL, parse response as Vec<GitHubItem> using .json().await
     b. If items.len() == expected_number_of_results, there's a next page:
        - Extract current page number from URL using regex
        - Increment page number
        - Replace in URL to build next page URL
        - Return as urls in ScrapeResult
     c. If fewer items, this is the last page — return empty urls
```

**New concept — pagination:** The spider discovers the "next page" URL by incrementing the page number in the query string. This URL goes back to the scheduler, which queues it like any other URL.

**Headers to set:**
```rust
headers.insert("Accept", HeaderValue::from_static("application/vnd.github.v3+json"));
```

**Checklist:**
- [ ] Create `GitHubSpider` struct with constructor
- [ ] Define `GitHubItem` with serde derives
- [ ] Implement `Spider` trait
- [ ] `cargo build` passes
- [ ] `cargo run -- run -s github` prints GitHub user data

---

### Step 10: Build the CVE Spider

**Goal:** Spider that fetches recent CVE vulnerability data from the cve.circl.lu JSON API.

**File:** `src/spiders/cvedetails.rs`

We use `https://cve.circl.lu/api/last` — a free, unauthenticated JSON API that returns
the latest published CVEs in CVE 5.x format. Unlike cve.org (which is a JavaScript SPA
and can't be scraped with reqwest), cve.circl.lu returns server-rendered JSON.

This spider follows the same JSON-based pattern as the GitHub spider — no HTML parsing needed.

```
What to implement:

1. CveSpider struct:
   - http_client: reqwest::Client (with 6s timeout, User-Agent)

2. Cve struct (derive Debug, Clone, Serialize, Deserialize):
   - cve_id: String (e.g., "CVE-2024-1234")
   - summary: String
   - cvss: Option<f64>
   - cwe_id: Option<String>
   - published: String
   - modified: String
   - references: Vec<String>

3. Raw JSON structs for deserialization (the API returns CVE 5.x format):
   - CveRecord: the top-level object from /api/last
     Fields: id (String), summary (String), cvss (Option<f64>),
             cwe (Option<String>), Published (String), Modified (String),
             references (Vec<String>)
   Note: field names match the JSON keys from cve.circl.lu (e.g., "Published"
   with capital P). Use #[serde(rename = "...")] or #[serde(alias = "...")] 
   where field names don't match Rust conventions.

4. Implement Spider for CveSpider:
   - name(): "cvedetails"
   - start_urls(): vec!["https://cve.circl.lu/api/last"]
   - scrape(url):
     a. GET the URL, parse response as Vec<CveRecord> using .json().await
     b. Convert each CveRecord into a Cve item
     c. No pagination — /api/last returns a single batch of recent CVEs
     d. Return items with empty urls (no next pages to crawl)
```

**Key API endpoint:**
- `GET https://cve.circl.lu/api/last` — returns latest CVEs as a JSON array

**Example JSON record from the API:**
```json
{
  "id": "CVE-2024-12345",
  "summary": "A vulnerability in ...",
  "cvss": 7.5,
  "cwe": "CWE-79",
  "Published": "2024-06-15T00:00:00",
  "Modified": "2024-06-16T00:00:00",
  "references": ["https://example.com/advisory"]
}
```

**Checklist:**
- [ ] Create `CveSpider` struct with constructor
- [ ] Define `Cve` and `CveRecord` structs with serde derives
- [ ] Implement `Spider` trait with JSON parsing
- [ ] `cargo build` passes
- [ ] `cargo run -- run -s cvedetails` prints CVE data

---

### Step 11: Build the SQLite Processor

**Goal:** Create a processor that persists scraped items to a SQLite database.

**File:** `src/processors/sqlite.rs`

This is where we add real persistence — the book just prints to stdout.

```
What to implement:

1. SqliteProcessor struct:
   - conn: Arc<tokio::sync::Mutex<rusqlite::Connection>>
   (rusqlite::Connection is not Send, so we wrap in tokio::sync::Mutex
    and use spawn_blocking for actual DB operations)

2. SqliteProcessor::new(db_path: &str) constructor:
   - Open or create SQLite database at db_path
   - Create table if not exists:
     CREATE TABLE IF NOT EXISTS items (
         id INTEGER PRIMARY KEY AUTOINCREMENT,
         spider TEXT NOT NULL,
         data TEXT NOT NULL,
         created_at TEXT DEFAULT CURRENT_TIMESTAMP
     )
   - Return SqliteProcessor with wrapped connection

3. Implement Processor<T> for SqliteProcessor
   where T: Send + serde::Serialize + 'static:
   - Serialize item to JSON string with serde_json::to_string()
   - Lock the connection
   - Insert: INSERT INTO items (spider, data) VALUES (?, ?)
   - Return Ok(())

Alternative: Instead of a generic JSON column, you could create
spider-specific tables. Start with the generic approach — you can
refine later.
```

**New concept — `rusqlite` with tokio:**

`rusqlite::Connection` is synchronous and not `Send`. To use it from async code:
- Wrap in `Arc<tokio::sync::Mutex<>>` so only one task uses it at a time
- Or use `tokio::task::spawn_blocking()` for the actual DB calls

The Mutex approach is simpler for a single-writer crawler.

**Checklist:**
- [ ] Create `SqliteProcessor` struct with constructor
- [ ] Implement `Processor<T>` for any `T: Serialize`
- [ ] Add `pub use sqlite::SqliteProcessor;` to `processors/mod.rs`
- [ ] Wire into `main.rs` (add a `--output sqlite` flag or just swap PrintProcessor)
- [ ] `cargo build` passes
- [ ] Run crawler, then verify: `sqlite3 crawl_results.db "SELECT * FROM items LIMIT 5;"`

---

### Step 12: Add Test Targets

**Goal:** Add test targets to the devcontainer for local testing.

**What to do:**

1. Create a test spider that scrapes your local nginx server (`www.lab.test`)
   instead of hitting real websites during development:

```rust
// src/spiders/local_test.rs
pub struct LocalTestSpider {
    http_client: reqwest::Client,
}

// Scrapes links from www.lab.test
// Good for testing the crawler pipeline without hitting external sites
```

2. Add test HTML pages to `test-targets/web/` with links between them
   so the crawler has pages to discover and follow.

**Checklist:**
- [ ] Create `LocalTestSpider` that targets `www.lab.test`
- [ ] Add 3-4 linked test pages in `test-targets/web/`
- [ ] Test full pipeline: crawl -> scrape -> process -> SQLite
- [ ] Verify no duplicate URLs are visited

---

### Step 13: Final Polish

**Goal:** Clean up, format, and verify everything works end-to-end.

- [ ] `cargo fmt` — format all code
- [ ] `cargo clippy` — fix all warnings
- [ ] `cargo build` — clean compile
- [ ] `cargo run -- spiders` — lists all spiders
- [ ] `cargo run -- run -s github` — crawls GitHub org members
- [ ] `cargo run -- run -s cvedetails` — crawls CVE data from cve.circl.lu
- [ ] Verify SQLite database has results
- [ ] Verify no busy-wait polling in crawler (grep for `sleep` — should only be the politeness delay)
- [ ] Verify clean shutdown (no hanging tasks)

---

## Summary of What You'll Learn

| Concept | Where |
|---------|-------|
| Native async traits (no `async_trait` crate) | Spider + Processor traits |
| Actor pattern with `mpsc` channels | Scheduler actor |
| Associated types on traits | `Spider::Item` |
| `AtomicUsize` for lock-free counting | Active scraper tracking |
| `for_each_concurrent` stream processing | Scraper + processor workers |
| Bounded channels for backpressure | All inter-actor communication |
| HTML parsing with `select` | CVE details spider |
| JSON API consumption with `serde` | GitHub spider |
| SQLite persistence with `rusqlite` | SQLite processor |
| Separation of concerns (Spider vs Processor) | Architecture |
| Clean shutdown via channel close propagation | Crawler::run |
