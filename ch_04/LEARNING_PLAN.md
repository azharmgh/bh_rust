# Chapter 4: Adding Modules with Closures

## What You'll Build

You'll evolve the chapter 2 scanner into a **modular vulnerability scanner** with a plugin architecture. By the end, your scanner will:

- Accept CLI commands (`scan <target>` and `modules` to list available checks)
- Discover subdomains using **multiple sources** (crt.sh + Web Archive) via pluggable modules
- Scan ports on discovered subdomains
- Run **14 HTTP vulnerability checks** against every open port (CVEs, misconfigurations, information disclosures)
- Use a **functional pattern** (structs with closures) so new modules can be added without changing core logic

## What's New Compared to Chapter 2

| Chapter 2 | Chapter 4 |
|-----------|-----------|
| Hardcoded crt.sh subdomain lookup | Pluggable subdomain modules via `SubdomainModule` struct |
| No vulnerability scanning | 14 HTTP vulnerability scanner modules via `HttpModule` struct |
| `std::env::args()` for CLI | `clap` for subcommands and help text |
| No logging | `log` + `env_logger` for structured logging |
| Single file for subdomains | `modules/` directory with `http/` and `subdomains/` subfolders |
| Basic error type | Extended error type with more variants |

## How This Differs from the Book

The book uses **trait objects** (`Box<dyn Trait>` + `async_trait` crate). We use a **functional alternative**: structs that hold metadata + a closure for the async logic. This means:

- No `trait` definitions needed for modules
- No `async_trait` dependency
- Each module is a **constructor function** that returns a struct, not a type with multiple `impl` blocks
- Less boilerplate per module
- Still uses one layer of dynamic dispatch (`Box<dyn Fn>`) internally

Both approaches produce the same scanner behavior. The book's approach is more traditional OOP-in-Rust; ours is more functional.

---

## Prerequisites

- Completed chapters 1-3 (working Rust toolchain, familiar with async/await and tokio)
- The ch_02 tricoder code (we'll copy it as our starting point)

---

## Rust Concepts You'll Learn

### 1. Closures (anonymous functions that capture their environment)

A **closure** is a function you define inline that can capture variables from its surrounding scope:

```rust
let greeting = "hello";
let greet = |name: &str| println!("{} {}", greeting, name);
greet("world"); // prints "hello world"
```

Key differences from regular functions:
- **Closures can capture variables** from the scope where they're defined
- **Type is anonymous** -- each closure has a unique type, even if signatures match
- **Can be stored** in `Box<dyn Fn(...)>` when you need to put different closures in one collection

### 2. `Box<dyn Fn>` -- Storing Closures

Since each closure has a unique type, you can't put different closures in a `Vec` directly. This fails:

```rust
let add_one = |x: i32| x + 1;
let add_two = |x: i32| x + 2;

// ERROR: won't compile!
let operations = vec![add_one, add_two];
```

Even though both closures take an `i32` and return an `i32`, the compiler gives each one a unique, anonymous type (something like `closure@main.rs:1:15` and `closure@main.rs:2:15`). A `Vec` can only hold one type, so it rejects this.

Wrapping them in `Box<dyn Fn(...)>` **erases** the concrete type. The compiler forgets the specific closure type and only remembers "this thing is callable with `(i32) -> i32`":

```rust
let add_one = |x: i32| x + 1;
let add_two = |x: i32| x + 2;

// Box<dyn Fn> erases the different types -- now they're all "Box<dyn Fn(i32) -> i32>"
let operations: Vec<Box<dyn Fn(i32) -> i32>> = vec![
    Box::new(add_one),
    Box::new(add_two),
];

for op in &operations {
    println!("{}", op(10)); // prints 11, then 12
}
```

- `Box` -- puts the closure on the heap (needed because its size is unknown at compile time)
- `dyn Fn(i32) -> i32` -- means "any callable thing that takes an i32 and returns an i32"
- At runtime, the compiler uses a **vtable** (a lookup table of function pointers) to figure out which closure's code to call -- this is called **dynamic dispatch**

### 3. `Fn` vs `FnMut` vs `FnOnce`

Rust has three closure traits:

| Trait | Can call... | Captures by... | Use when... |
|-------|------------|----------------|-------------|
| `Fn` | Many times | Shared reference (`&`) | Read-only access to captured vars |
| `FnMut` | Many times | Mutable reference (`&mut`) | Needs to modify captured vars |
| `FnOnce` | Once | Ownership (move) | Consumes captured vars |

We'll use `Fn` because our scan closures are called many times and only read their captured state (like a pre-compiled regex).

### 4. `move` Closures

The `move` keyword forces a closure to take **ownership** of captured variables instead of borrowing them:

```rust
fn make_greeter(greeting: String) -> Box<dyn Fn(&str) -> String> {
    // `move` takes ownership of `greeting` -- the closure owns it
    Box::new(move |name| format!("{} {}", greeting, name))
}
```

Without `move`, the closure would try to borrow `greeting`, but `greeting` would be dropped when `make_greeter` returns. `move` ensures the closure keeps `greeting` alive.

### 5. `Pin<Box<dyn Future>>` -- Boxed Futures

This is the same problem as closures, but for async. When you write `async { ... }`, Rust creates a **Future** -- a value that represents work-in-progress. Just like closures, each `async` block gets its own unique anonymous type. To store different async blocks in the same struct, we need to erase their types.

**The type alias:**

```rust
use std::future::Future;
use std::pin::Pin;

type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;
```

Let's break down each layer from inside out:

- `dyn Future<Output = T>` -- "some future that eventually produces a value of type `T`" (type-erased, like `dyn Fn`)
- `Box<...>` -- puts it on the heap (needed because the future's size is unknown at compile time)
- `Pin<...>` -- **prevents the future from being moved to a different memory address**. This matters because async blocks can contain references to their own local variables (self-referential). If the future moved, those internal references would point to the wrong memory. `Pin` is the compiler's guarantee that this won't happen.
- `Send` -- the future can be sent between threads (required by tokio's multi-threaded runtime)
- `'a` -- the future can borrow data (like function arguments) that lives at least as long as `'a`

**How you create one -- `Box::pin(async move { ... })`:**

```rust
// A closure that returns a boxed future
let scan = Box::new(|client: &Client, endpoint: &str| -> BoxFuture<'_, Result<(), Error>> {
    //                                                            ^^
    //                              '_ means "borrow client and endpoint for the future's lifetime"

    Box::pin(async move {
    //       ^^^^^^^^^^^ Box::pin does two things:
    //       1. Box::new -- puts the future on the heap
    //       2. Pin::new -- pins it so it can't move

        // Inside here, you can use .await
        let res = client.get(endpoint).send().await?;
        //                                   ^^^^^^ .await pauses here, returns control to tokio
        //                                          tokio runs other tasks, then resumes this one

        println!("Status: {}", res.status());
        Ok(())
    })
});

// Call it:
let future = scan(&http_client, "http://example.com");  // returns a BoxFuture (not yet running)
let result = future.await;                               // NOW it runs
```

**Why `async move` and not just `async`?**
The `move` keyword makes the async block take ownership of `client` and `endpoint`. Without it, the async block would try to borrow them, but the borrow might not live long enough (the closure returns the future, and the caller `.await`s it later).

**Don't worry if this feels complex.** In practice, the pattern is always the same: `Box::pin(async move { ... })`. You'll write it once, then copy-paste it for each module.

### 6. The Module Pattern: Structs with Closures

Instead of defining a trait and implementing it for each module type, we define **one struct** that holds both data and behavior:

```rust
// One concrete struct for ALL HTTP modules
struct HttpModule {
    pub name: &'static str,
    pub description: &'static str,
    pub scan: Box<dyn for<'a> Fn(&'a Client, &'a str) -> BoxFuture<'a, Result<Option<HttpFinding>, Error>> + Send + Sync>,
}
```

**What is `for<'a>`?** This is a **higher-ranked trait bound** (HRTB). It means "this closure works for *any* lifetime `'a`." Without it, the compiler sees two `&` references (`&Client`, `&str`) and a `'_` in the return type and can't figure out which reference the return borrows from. `for<'a>` tells it: "both references share the same lifetime `'a`, and the returned future borrows for that same `'a`." You'll see this pattern whenever a closure takes references and returns a future that borrows them.

Each module is a **constructor function**:

```rust
fn dotenv_module() -> HttpModule {
    HttpModule {
        name: "http/dotenv",
        description: "Check for .env file disclosure",
        scan: Box::new(|client, endpoint| Box::pin(async move {
            let url = format!("{}/.env", endpoint);
            let res = client.get(&url).send().await?;
            if res.status().is_success() {
                Ok(Some(HttpFinding::DotEnvFileDisclosure(url)))
            } else {
                Ok(None)
            }
        })),
    }
}
```

The registry is just a function returning a `Vec`:

```rust
fn all_http_modules() -> Vec<HttpModule> {
    vec![
        dotenv_module(),
        ds_store_module(),
        git_head_module(),
        // ...
    ]
}
```

**Why this works:** every `HttpModule` is the *same concrete type*. The closure inside each one is different, but the struct is always `HttpModule`. No trait objects needed at the struct level.

### 7. Closures with State (Captured Variables)

Some modules need state, like a pre-compiled regex. The closure captures it:

```rust
fn directory_listing_module() -> HttpModule {
    // State: compiled once when the module is created
    let regex = Regex::new(r"<title>Index of .*</title>").unwrap();

    HttpModule {
        name: "http/directory_listing",
        description: "Check for directory listing",
        scan: Box::new(move |client, endpoint| {
            let regex = regex.clone(); // Clone for the async block
            Box::pin(async move {
                let res = client.get(endpoint).send().await?;
                let body = res.text().await?;
                if regex.is_match(&body) {
                    Ok(Some(HttpFinding::DirectoryListingDisclosure(endpoint.to_string())))
                } else {
                    Ok(None)
                }
            })
        }),
    }
}
```

**Why `regex.clone()` inside the closure?** The outer closure is `Fn` (called multiple times), so it can't *move* `regex` into the async block. Instead it clones it for each call. `Regex::clone()` is cheap -- it shares the compiled pattern via internal `Arc`.

### 8. CLI Parsing with `clap`

Instead of manually parsing `std::env::args()`, `clap` gives you subcommands, help text, and validation:

```rust
use clap::{Arg, Command};

let cli = Command::new("tricoder")
    .subcommand(Command::new("modules").about("List all modules"))
    .subcommand(
        Command::new("scan").about("Scan a target").arg(
            Arg::new("target").required(true).index(1),
        ),
    )
    .arg_required_else_help(true)
    .get_matches();
```

### 9. Logging with `log` + `env_logger`

Instead of `println!` for debug output, use structured logging:

```rust
log::info!("Scanning: {}", target);    // informational
log::error!("Failed: {}", err);        // errors
log::debug!("Details: {}", detail);    // verbose debug info
```

`env_logger` reads the `RUST_LOG` environment variable to control what gets printed.

### 10. Rust Module System (files and folders)

Rust maps its module system to the filesystem:

```
src/
  modules/
    mod.rs          -- declares: mod http; mod subdomains;
    http/
      mod.rs        -- declares each vulnerability module
      dotenv.rs
      ...
    subdomains/
      mod.rs        -- declares: mod crtsh; mod web_archive;
      crtsh.rs
      web_archive.rs
```

- `mod.rs` in a folder = the module's entry point
- `pub use` re-exports items so parent modules can access them cleanly
- `pub(crate)` makes things visible within the crate but not to external users

---

## Security Concepts You'll Learn

### Information Disclosure Vulnerabilities

These are misconfigurations where sensitive files are publicly accessible:

| Vulnerability | What It Checks | Why It Matters |
|--------------|----------------|----------------|
| `.env` disclosure | `GET /.env` returns 200 | Leaks database passwords, API keys, secrets |
| `.DS_Store` disclosure | `GET /.DS_Store` has macOS signature bytes | Leaks directory structure (file/folder names) |
| `.git/HEAD` disclosure | `GET /.git/HEAD` starts with `ref:` | Leaks git branch info; full source code may be downloadable |
| `.git/config` disclosure | `GET /.git/config` has branch definitions | Leaks remote URLs, potentially internal repo paths |
| `.git/` directory listing | `GET /.git/` lists HEAD, refs, objects | Full git repo is exposed |
| Directory listing | Page title contains "Index of" | Server lists all files in a directory |

### Unauthenticated Access to Admin Dashboards

Services deployed without authentication:

| Vulnerability | What It Checks | Why It Matters |
|--------------|----------------|----------------|
| Elasticsearch | Response contains "you know, for search" | Full database read/write access |
| Kibana | Page contains Kibana HTML markers | View all indexed data, dashboards |
| Prometheus | Title contains "Prometheus" | View all metrics, potentially secrets |
| Traefik | Page contains Traefik HTML markers | View routing config, internal services |
| etcd | `/version` returns etcd info | Read/write to key-value store (Kubernetes secrets!) |
| GitLab open registration | Page says "self-managed instance" + "Register" | Anyone can create accounts on private GitLab |

### Known CVEs (Common Vulnerabilities and Exposures)

| CVE | Product | Type | What It Does |
|-----|---------|------|-------------|
| CVE-2017-9506 | Jira | SSRF | Jira's OAuth endpoint fetches arbitrary URLs -- attacker can scan internal network through Jira |
| CVE-2018-7600 | Drupal ("Drupalgeddon2") | RCE | Unauthenticated remote code execution via form API |

**What is SSRF?** Server-Side Request Forgery. You trick a server into making HTTP requests on your behalf. If the server is inside a corporate network, you can use it to reach internal services that aren't exposed to the internet.

**What is RCE?** Remote Code Execution. The attacker runs arbitrary commands on the target server without authentication. This is the most critical class of vulnerability.

---

## Step-by-Step Implementation Plan

### Step 0: Set Up the Project

**Goal:** Copy ch_02 code as the starting point and add new dependencies.

1. Copy all source files from `ch_02/tricoder/src/` into `ch_04/tricoder/src/`
2. Update `ch_04/tricoder/Cargo.toml` with the dependencies below
3. Verify it compiles: `cd ch_04/tricoder && cargo build`

**Cargo.toml dependencies:**

```toml
[dependencies]
tokio = { version = "1", features = ["full"] }
thiserror = "2"
anyhow = "1"
reqwest = { version = "0.13", default-features = false, features = ["json", "rustls"] }
serde = { version = "1", features = ["derive"] }
hickory-resolver = { version = "0.25", features = ["tokio"] }
futures = "0.3"
tokio-stream = "0.1"
log = "0.4"
env_logger = "0.11"
clap = { version = "4", features = ["cargo"] }
regex = "1"
url = "2"
```

> **Note on crate updates from the book:**
> - `trust-dns-resolver` was renamed to `hickory-resolver` 0.25
>   - `TokioAsyncResolver` is now `TokioResolver`
>   - `TokioResolver::tokio(config, opts)` is now a builder: `TokioResolver::builder_with_config(config, TokioConnectionProvider::default()).with_options(opts).build()`
>   - `TokioConnectionProvider` is imported from `hickory_resolver::name_server::TokioConnectionProvider`
>   - Feature flag is `tokio` (not `tokio-runtime`)
> - `reqwest` 0.11 -> 0.13 (feature `rustls-tls` renamed to `rustls`)
> - `clap` v3 -> v4 (use `.get_one::<String>()` instead of `.value_of()`)
> - `thiserror` v1 -> v2
> - `env_logger` 0.9 -> 0.11
> - No `async-trait` needed (we use closures instead)

**Verify:** `cargo build` compiles the ch_02 code in the ch_04 directory.

---

### Step 1: Define the Module Structs and Data Types

**Goal:** Create the struct definitions for the module system and the shared data types.

**Files to create/modify:**
- `src/modules/mod.rs` (new)
- Remove `src/model.rs` (its types move into `modules/mod.rs`)

**What to do:**

1. Create the directory `src/modules/`

2. Create `src/modules/mod.rs` with:

   ```rust
   use crate::Error;
   use reqwest::Client;
   use std::future::Future;
   use std::pin::Pin;

   mod http;
   mod subdomains;

   // Type alias for boxed futures -- keeps signatures readable
   pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

   // ---- Data types ----

   #[derive(Debug, Clone)]
   pub struct Subdomain {
       pub domain: String,
       pub open_ports: Vec<Port>,
   }

   #[derive(Debug, Clone)]
   pub struct Port {
       pub port: u16,
       pub is_open: bool,
       pub findings: Vec<HttpFinding>,
   }

   #[derive(Debug, Clone)]
   pub enum HttpFinding {
       DotEnvFileDisclosure(String),
       DsStoreFileDisclosure(String),
       DirectoryListingDisclosure(String),
       // ... (add variants as you build modules)
   }

   // ---- Module structs ----

   pub struct SubdomainModule {
       pub name: &'static str,
       pub description: &'static str,
       pub enumerate: Box<dyn Fn(&str) -> BoxFuture<'_, Result<Vec<String>, Error>> + Send + Sync>,
   }

   pub struct HttpModule {
       pub name: &'static str,
       pub description: &'static str,
       pub scan: Box<dyn for<'a> Fn(&'a Client, &'a str) -> BoxFuture<'a, Result<Option<HttpFinding>, Error>> + Send + Sync>,
   }

   // ---- Registry functions ----

   pub fn all_subdomains_modules() -> Vec<SubdomainModule> {
       vec![
           // modules will be added in later steps
       ]
   }

   pub fn all_http_modules() -> Vec<HttpModule> {
       vec![
           // modules will be added in later steps
       ]
   }
   ```

3. Update `src/main.rs`: replace `mod model;` with `mod modules;` and update any `use model::` imports to `use modules::`.

**Key concept -- why `&'static str` for name/description?**
String literals like `"http/dotenv"` have type `&'static str` -- they live for the entire program. Using `&'static str` instead of `String` avoids heap allocation for constant metadata.

**Verify:** `cargo build` compiles (with temporary warnings about unused fields -- that's fine).

---

### Step 2: Convert the crt.sh Subdomain Lookup into a Module

**Goal:** Take the existing subdomain enumeration code from `src/subdomains.rs` and wrap it as a `SubdomainModule`.

**Files to create/modify:**
- `src/modules/subdomains/mod.rs` (new)
- `src/modules/subdomains/crtsh.rs` (new)
- Remove `src/subdomains.rs` (logic moves into the module)

**What to do:**

1. Create `src/modules/subdomains/` directory

2. Create `src/modules/subdomains/crtsh.rs`:

   ```rust
   use crate::modules::SubdomainModule;
   use crate::Error;
   use serde::Deserialize;
   use std::collections::HashSet;

   #[derive(Debug, Deserialize, Clone)]
   struct CrtShEntry {
       name_value: String,
   }

   pub fn module() -> SubdomainModule {
       SubdomainModule {
           name: "subdomains/crtsh",
           description: "Use crt.sh to find subdomains",
           enumerate: Box::new(|domain| Box::pin(async move {
               let url = format!("https://crt.sh/?q=%25.{}&output=json", domain);
               let res = reqwest::get(&url).await?;

               if !res.status().is_success() {
                   return Err(Error::InvalidHttpResponse("subdomains/crtsh".to_string()));
               }

               let entries: Vec<CrtShEntry> = match res.json().await {
                   Ok(info) => info,
                   Err(_) => return Err(Error::InvalidHttpResponse("subdomains/crtsh".to_string())),
               };

               let subdomains: HashSet<String> = entries
                   .into_iter()
                   .flat_map(|entry| {
                       entry.name_value
                           .split('\n')
                           .map(|s| s.trim().to_string())
                           .collect::<Vec<String>>()
                   })
                   .filter(|s| !s.contains('*'))
                   .collect();

               Ok(subdomains.into_iter().collect())
           })),
       }
   }
   ```

3. Create `src/modules/subdomains/mod.rs`:
   ```rust
   mod crtsh;
   pub use crtsh::module as crtsh_module;
   ```

4. Update `src/modules/mod.rs`:
   - Add `mod subdomains;`
   - Update `all_subdomains_modules()`:
     ```rust
     pub fn all_subdomains_modules() -> Vec<SubdomainModule> {
         vec![
             subdomains::crtsh_module(),
         ]
     }
     ```

5. Delete `src/subdomains.rs`

**Verify:** `cargo build` compiles. The crt.sh logic is now a module.

---

### Step 3: Add the Web Archive Subdomain Module

**Goal:** Add a second subdomain source to demonstrate the plugin architecture.

**Files to create:**
- `src/modules/subdomains/web_archive.rs`

**What to do:**

1. Create `src/modules/subdomains/web_archive.rs`:

   ```rust
   use crate::modules::SubdomainModule;
   use crate::Error;
   use serde::Deserialize;
   use std::collections::HashSet;
   use url::Url;

   #[derive(Clone, Debug, Deserialize)]
   struct WebArchiveResponse(Vec<Vec<String>>);

   pub fn module() -> SubdomainModule {
       SubdomainModule {
           name: "subdomains/webarchive",
           description: "Use web.archive.org to find subdomains",
           enumerate: Box::new(|domain| Box::pin(async move {
               let url = format!(
                   "https://web.archive.org/cdx/search/cdx?matchType=domain&fl=original&output=json&collapse=urlkey&url={}",
                   domain
               );
               let res = reqwest::get(&url).await?;

               if !res.status().is_success() {
                   return Err(Error::InvalidHttpResponse("subdomains/webarchive".to_string()));
               }

               let response: WebArchiveResponse = match res.json().await {
                   Ok(info) => info,
                   Err(_) => return Err(Error::InvalidHttpResponse("subdomains/webarchive".to_string())),
               };

               let subdomains: HashSet<String> = response.0
                   .into_iter()
                   .flatten()
                   .filter_map(|raw_url| {
                       Url::parse(&raw_url)
                           .ok()
                           .and_then(|parsed| parsed.host_str().map(|h| h.to_string()))
                   })
                   .collect();

               Ok(subdomains.into_iter().collect())
           })),
       }
   }
   ```

2. Register in `src/modules/subdomains/mod.rs`:
   ```rust
   mod crtsh;
   pub use crtsh::module as crtsh_module;
   mod web_archive;
   pub use web_archive::module as web_archive_module;
   ```

3. Add to `all_subdomains_modules()` in `src/modules/mod.rs`

**New Rust concept -- the `url` crate:**
```rust
use url::Url;
let parsed = Url::parse("https://sub.example.com/path")?;
let host = parsed.host_str(); // Some("sub.example.com")
```

**Verify:** `cargo build` compiles. Both subdomain sources are now registered.

---

### Step 4: Create the DNS Resolver Module

**Goal:** Extract DNS resolution into its own module for cleaner code.

**Files to create/modify:**
- `src/dns.rs` (new, replaces the `resolves` function from `subdomains.rs`)

**What to do:**

1. Create `src/dns.rs` with:
   - A type alias: `pub type Resolver = Arc<TokioResolver>` (wraps the resolver in `Arc` so it can be shared across async tasks)
   - `pub fn new_resolver() -> Resolver` -- creates and configures the DNS resolver
   - `pub async fn resolves(resolver: &Resolver, domain: Subdomain) -> Option<Subdomain>` -- returns `Some(domain)` if DNS lookup succeeds, `None` otherwise

   ```rust
   use crate::modules::Subdomain;
   use std::sync::Arc;
   use std::time::Duration;
   use hickory_resolver::{
       config::{ResolverConfig, ResolverOpts},
       name_server::TokioConnectionProvider,
       TokioResolver,
   };

   pub type Resolver = Arc<TokioResolver>;

   pub fn new_resolver() -> Resolver {
       let mut opts = ResolverOpts::default();
       opts.timeout = Duration::from_secs(4);

       let resolver = TokioResolver::builder_with_config(
           ResolverConfig::default(),
           TokioConnectionProvider::default(),
       )
       .with_options(opts)
       .build();

       Arc::new(resolver)
   }

   pub async fn resolves(dns_resolver: &Resolver, domain: Subdomain) -> Option<Subdomain> {
       if dns_resolver.lookup_ip(domain.domain.as_str()).await.is_ok() {
           return Some(domain);
       }
       None
   }
   ```

2. Update `src/main.rs` to add `mod dns;`

**Key concept -- `Arc` (Atomic Reference Counting):**
`Arc<T>` lets multiple async tasks share ownership of the same value. Cloning an `Arc` is cheap -- it just increments an atomic counter, not copies the data. This is required because the DNS resolver is used across many concurrent tasks running on different threads.

**When to use `Arc` vs just passing a reference:**
- A `&T` borrow works if you can prove the data lives long enough (single-threaded, known lifetime)
- `Arc<T>` is needed when data is shared across `tokio::spawn` tasks or `buffer_unordered` streams, because the compiler can't prove when each task finishes

**Verify:** `cargo build` compiles.

---

### Step 5: Update Error Types

**Goal:** Extend the error enum to handle new failure modes.

**File to modify:**
- `src/error.rs`

**What to do:**

```rust
use thiserror::Error;

#[derive(Error, Debug, Clone)]
pub enum Error {
    #[error("Usage: tricoder <kerkour.com>")]
    CliUsage,
    #[error("Reqwest: {0}")]
    Reqwest(String),
    #[error("tokio join error: {0}")]
    TokioJoinError(String),
    #[error("{0}: Invalid HTTP response")]
    InvalidHttpResponse(String),
}

impl std::convert::From<reqwest::Error> for Error {
    fn from(err: reqwest::Error) -> Self {
        Error::Reqwest(err.to_string())
    }
}

impl std::convert::From<tokio::task::JoinError> for Error {
    fn from(err: tokio::task::JoinError) -> Self {
        Error::TokioJoinError(err.to_string())
    }
}
```

**Key concept -- `From` trait and the `?` operator:**
When you write `let res = http_client.get(&url).send().await?;`, the `?` does two things:
1. If `Ok(val)` -- unwraps and continues
2. If `Err(e)` -- calls `From::from(e)` to convert to your error type, then returns early

So `impl From<reqwest::Error> for Error` lets `?` automatically convert reqwest errors into your `Error` type. Without it, you'd have to `.map_err(|e| Error::Reqwest(e.to_string()))` every time.

**Why clone `Error` fields as `String` instead of wrapping the original error?**
`reqwest::Error` and `tokio::task::JoinError` don't implement `Clone`. Our `Error` enum derives `Clone` (useful for sending errors across async boundaries), so we convert them to `String` first.

**Verify:** `cargo build` compiles.

---

### Step 6: Rewrite the CLI with `clap`

**Goal:** Replace manual arg parsing with `clap` subcommands.

**Files to create/modify:**
- `src/cli.rs` (new -- contains the scan orchestration logic)
- `src/main.rs` (simplified to just CLI parsing + dispatch)

**What to do:**

1. Create `src/cli.rs` with two public functions:
   - `pub fn modules()` -- prints all registered modules
   - `pub fn scan(target: &str) -> Result<(), Error>` -- placeholder, will be filled in Step 7

   ```rust
   use crate::{modules, Error};

   pub fn modules() {
       let http_modules = modules::all_http_modules();
       let subdomains_modules = modules::all_subdomains_modules();

       println!("Subdomains modules:");
       for module in &subdomains_modules {
           println!("    {}: {}", module.name, module.description);
       }

       println!("HTTP modules:");
       for module in &http_modules {
           println!("    {}: {}", module.name, module.description);
       }
   }

   pub fn scan(target: &str) -> Result<(), Error> {
       log::info!("Scanning: {}", target);
       // TODO: implement in Step 7
       Ok(())
   }
   ```

2. Rewrite `src/main.rs`:

   ```rust
   use anyhow::Result;
   use clap::{Arg, Command};
   use std::env;

   mod cli;
   mod common_ports;
   mod dns;
   mod error;
   mod modules;
   mod ports;
   pub use error::Error;

   fn main() -> Result<()> {
       env::set_var("RUST_LOG", "info,hickory_proto=error");
       env_logger::init();

       let cli = Command::new(clap::crate_name!())
           .version(clap::crate_version!())
           .about("A fast, modular security scanner")
           .subcommand(Command::new("modules").about("List all modules"))
           .subcommand(
               Command::new("scan").about("Scan a target").arg(
                   Arg::new("target")
                       .help("The domain name to scan")
                       .required(true)
                       .index(1),
               ),
           )
           .arg_required_else_help(true)
           .get_matches();

       if cli.subcommand_matches("modules").is_some() {
           cli::modules();
       } else if let Some(matches) = cli.subcommand_matches("scan") {
           let target = matches.get_one::<String>("target").unwrap();
           cli::scan(target)?;
       }

       Ok(())
   }
   ```

**clap v4 differences from v3 (the book uses v3):**
- `.value_of("target")` -> `.get_one::<String>("target")`
- `if let Some(_) = x` -> `if x.is_some()` (clippy prefers this)
- API is otherwise very similar

**Verify:** `cargo run -- modules` prints the module list. `cargo run -- --help` shows usage. `cargo run -- scan example.com` prints "Scanning: example.com".

---

### Step 7: Rewrite the Scan Pipeline with Streams

**Goal:** Replace the manual `tokio::spawn` + `join` pattern with `futures::stream` for controlled concurrency.

**File to modify:**
- `src/cli.rs`

**What to do:**

Rewrite `scan()` to build a tokio runtime and run a 4-step async pipeline:

```rust
use futures::{stream, StreamExt};
use reqwest::Client;
use std::collections::HashSet;
use std::time::{Duration, Instant};

use crate::dns;
use crate::modules::{self, Subdomain};
use crate::ports;
use crate::Error;

pub fn scan(target: &str) -> Result<(), Error> {
    log::info!("Scanning: {}", target);

    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .expect("Building tokio's runtime");

    let http_timeout = Duration::from_secs(10);
    let http_client = Client::builder().timeout(http_timeout).build()?;
    let dns_resolver = dns::new_resolver();

    let subdomains_concurrency = 20;
    let dns_concurrency = 100;
    let ports_concurrency = 200;
    let scan_start = Instant::now();

    let subdomains_modules = modules::all_subdomains_modules();

    runtime.block_on(async move {
        // Step 1: enumerate subdomains from all modules concurrently
        let mut subdomains: Vec<String> = stream::iter(subdomains_modules.into_iter())
            .map(|module| async move {
                let name = module.name;
                match (module.enumerate)(target).await {
                    Ok(new_subdomains) => Some(new_subdomains),
                    Err(err) => {
                        log::error!("{}: {}", name, err);
                        None
                    }
                }
            })
            .buffer_unordered(subdomains_concurrency)
            .filter_map(|domain| async { domain })
            .collect::<Vec<Vec<String>>>()
            .await
            .into_iter()
            .flatten()
            .collect();

        subdomains.push(target.to_string());

        // Step 2: dedup, filter, convert to Subdomain structs
        let subdomains: Vec<Subdomain> = HashSet::<String>::from_iter(subdomains.into_iter())
            .into_iter()
            .filter(|subdomain| subdomain.contains(target))
            .map(|domain| Subdomain {
                domain,
                open_ports: Vec::new(),
            })
            .collect();

        log::info!("Found {} domains", subdomains.len());

        // Step 3: filter out non-resolving domains
        let subdomains: Vec<Subdomain> = stream::iter(subdomains.into_iter())
            .map(|domain| dns::resolves(&dns_resolver, domain))
            .buffer_unordered(dns_concurrency)
            .filter_map(|domain| async move { domain })
            .collect()
            .await;

        // Step 4: scan ports
        let subdomains: Vec<Subdomain> = stream::iter(subdomains.into_iter())
            .map(|domain| {
                log::info!("Scanning ports for {}", &domain.domain);
                ports::scan_ports(ports_concurrency, domain)
            })
            .buffer_unordered(1)
            .collect()
            .await;

        for subdomain in &subdomains {
            println!("{}", subdomain.domain);
            for port in &subdomain.open_ports {
                println!("    {}", port.port);
            }
        }
    });

    let scan_duration = scan_start.elapsed();
    log::info!("Scan completed in {:?}", scan_duration);

    Ok(())
}
```

**Key concept -- `buffer_unordered(n)`:**
This is how you control concurrency with streams. It runs up to `n` futures at the same time. When one completes, the next one starts. This prevents launching thousands of tasks simultaneously.

```rust
.buffer_unordered(20)  // at most 20 concurrent tasks
```

**Why `buffer_unordered` instead of `buffer`?**
- `buffer(n)` -- maintains order (results come out in the same order as inputs)
- `buffer_unordered(n)` -- yields results as they complete (faster, but unordered)

Since we don't care about the order of subdomain/port results, `buffer_unordered` is the right choice.

**Note on `ports::scan_ports`:**
You'll need to update the function signature in `src/ports.rs` to accept a `concurrency: usize` parameter and use `stream::iter` + `buffer_unordered` internally (similar to the book's ch_04 version). Update it to use the `Subdomain` and `Port` types from `modules/mod.rs` instead of `model.rs`.

**Verify:** `cargo run -- scan example.com` enumerates subdomains, resolves DNS, and scans ports.

---

### Step 8: Build Your First HTTP Vulnerability Module

**Goal:** Understand the HTTP module pattern by building the simplest module.

**Files to create:**
- `src/modules/http/mod.rs`
- `src/modules/http/dotenv.rs`

**What to do:**

1. Create `src/modules/http/` directory

2. Create `src/modules/http/dotenv.rs`:

   ```rust
   use crate::modules::{HttpFinding, HttpModule};

   pub fn module() -> HttpModule {
       HttpModule {
           name: "http/dotenv",
           description: "Check for .env file disclosure",
           scan: Box::new(|client, endpoint| Box::pin(async move {
               let url = format!("{}/.env", endpoint);
               let res = client.get(&url).send().await?;

               if res.status().is_success() {
                   return Ok(Some(HttpFinding::DotEnvFileDisclosure(url)));
               }

               Ok(None)
           })),
       }
   }
   ```

3. Create `src/modules/http/mod.rs`:
   ```rust
   mod dotenv;
   pub use dotenv::module as dotenv_module;
   ```

4. Update `src/modules/mod.rs`:
   - Add `mod http;`
   - Update `all_http_modules()`:
     ```rust
     pub fn all_http_modules() -> Vec<HttpModule> {
         vec![
             http::dotenv_module(),
         ]
     }
     ```

**Compare with the book's trait-based approach:**

| Book (trait objects) | Our approach (closures) |
|---------------------|------------------------|
| `pub struct DotEnvDisclosure {}` | `pub fn module() -> HttpModule` |
| `impl DotEnvDisclosure { pub fn new() -> Self { ... } }` | *(not needed)* |
| `impl Module for DotEnvDisclosure { ... }` | `name:` and `description:` fields |
| `#[async_trait] impl HttpModule for DotEnvDisclosure { ... }` | `scan: Box::new(\|...\| Box::pin(async move { ... }))` |
| 4 blocks of code | 1 function |

**Verify:** `cargo build` compiles. `cargo run -- modules` shows the dotenv module.

---

### Step 9: Add Vulnerability Scanning to the Pipeline

**Goal:** Wire HTTP modules into the scan pipeline so they run against every open port.

**File to modify:**
- `src/cli.rs`

**What to do:**

After the port scanning step (Step 4 in the pipeline), add a 5th step:

```rust
println!("---------------------- Vulnerabilities ----------------------");

// Step 5: scan for vulnerabilities on every open port
let mut targets: Vec<(modules::HttpModule, String)> = Vec::new();
for subdomain in subdomains {
    for port in subdomain.open_ports {
        let http_modules = modules::all_http_modules();
        for http_module in http_modules {
            let target_url = format!("http://{}:{}", &subdomain.domain, port.port);
            targets.push((http_module, target_url));
        }
    }
}

let vulnerabilities_concurrency = 20;

stream::iter(targets.into_iter())
    .for_each_concurrent(vulnerabilities_concurrency, |(module, target)| {
        let http_client = http_client.clone();
        async move {
            match (module.scan)(&http_client, &target).await {
                Ok(Some(finding)) => println!("{:?}", &finding),
                Ok(None) => {}
                Err(err) => log::debug!("Error: {}", err),
            };
        }
    })
    .await;
```

**Key concept -- `for_each_concurrent` vs `buffer_unordered`:**
- `buffer_unordered(n)` -- collects results into a stream you can iterate (use when you need the output values)
- `for_each_concurrent(n, f)` -- runs a side-effect function for each item (use when you just want to print/log)

**Note the syntax difference:** with closures, you call `(module.scan)(&client, &target)` with parentheses around `module.scan` because `scan` is a field (not a method). Without the parens, Rust would look for a method called `scan` on the struct.

**Verify:** `cargo run -- scan example.com` runs the full pipeline including vulnerability checks.

---

### Step 10: Add All Remaining HTTP Modules

**Goal:** Implement the remaining 13 HTTP vulnerability modules.

**Files to create** (one per module in `src/modules/http/`):

Implement in order of complexity:

#### Simple (check if URL returns 200 + basic body check):

**1. `ds_store.rs`** -- Check for macOS `.DS_Store` file
```rust
// GET /.DS_Store, check first 8 bytes match signature
let signature: [u8; 8] = [0x0, 0x0, 0x0, 0x1, 0x42, 0x75, 0x64, 0x31];
let body = res.bytes().await?;
if body.len() >= 8 && body[..8] == signature { ... }
```

**2. `git_head.rs`** -- Check for `.git/HEAD` disclosure
```rust
// GET /.git/HEAD, check body starts with "ref:"
let body = res.text().await?;
if body.to_lowercase().trim().starts_with("ref:") { ... }
```

**3. `gitlab_open_registrations.rs`** -- Check for open GitLab registration
```rust
// Check body contains both markers
if body.contains("This is a self-managed instance of GitLab") && body.contains("Register") { ... }
```

**4. `etcd_unauthenticated_access.rs`** -- Check for etcd access
```rust
// GET /version, check body has etcd markers
if body.contains(r#""etcdserver""#) && body.contains(r#""etcdcluster""#) && body.len() < 200 { ... }
```

#### Medium (string matching on response body):

**5. `git_directory.rs`** -- Check for `.git/` directory listing
```rust
// GET /.git/, check body contains all expected entries
if body.contains("HEAD") && body.contains("refs") && body.contains("config")
   && body.contains("index") && body.contains("objects") { ... }
```

**6. `elasticsearch.rs`** -- Check for Elasticsearch access
```rust
// Parse JSON, check tagline
#[derive(Deserialize)]
struct ElasticsearchInfo { name: String, cluster_name: String, tagline: String }
let info: ElasticsearchInfo = res.json().await?;
if info.tagline.to_lowercase().contains("you know, for search") { ... }
```

**7. `prometheus.rs`** -- Check for Prometheus dashboard
```rust
if body.contains(r#"<title>Prometheus Time Series Collection and Processing Server</title>"#) { ... }
```

**8. `traefik.rs`** -- Check for Traefik dashboard
```rust
if (body.contains(r#"ng-app="traefik""#) && body.contains(r#"href="https://docs.traefik.io""#))
   || body.contains(r#"<title>Traefik</title>"#) { ... }
```

**9. `kibana.rs`** -- Check for Kibana access
```rust
if body.contains(r#"id="kibana-body""#) || body.contains("Loading Kibana") { ... }
```

#### Advanced (use regex -- captured in closure):

**10. `git_config.rs`** -- Check for `.git/config` disclosure
```rust
pub fn module() -> HttpModule {
    let regex = Regex::new(r#"\[branch "[^"]*"\]"#).unwrap();
    HttpModule {
        name: "http/git_config_disclosure",
        description: "Check for .git/config file disclosure",
        scan: Box::new(move |client, endpoint| {
            let regex = regex.clone();
            Box::pin(async move {
                let url = format!("{}/.git/config", endpoint);
                let res = client.get(&url).send().await?;
                if !res.status().is_success() { return Ok(None); }
                let body = res.text().await?;
                if regex.is_match(&body) {
                    return Ok(Some(HttpFinding::GitConfigDisclosure(url)));
                }
                Ok(None)
            })
        }),
    }
}
```

**11. `directory_listing.rs`** -- Check for enabled directory listing
```rust
let regex = Regex::new(r"<title>Index of .*</title>").unwrap();
// Same pattern as git_config -- capture regex, clone in closure
```

#### CVE checks (multi-step HTTP requests):

**12. `cve_2017_9506.rs`** -- Jira SSRF
```rust
// GET /plugins/servlet/oauth/users/icon-uri?consumerUri=https://google.com/robots.txt
// If response contains "user-agent: *" and "disallow" -> SSRF confirmed
// (Jira fetched google's robots.txt through its internal network)
```

**13. `cve_2018_7600.rs`** -- Drupalgeddon2 (most complex)
```rust
// This is a two-step check:
// 1. POST to endpoint with crafted form data containing a token
// 2. Extract form_build_id from response using regex
// 3. POST again with the form_build_id
// 4. If response contains the token -> RCE confirmed
let form_regex = Regex::new(r#"<input type="hidden" name="form_build_id" value="([^"]+)" />"#).unwrap();
// Capture regex, use in two-step async flow
```

**For each module:**
1. Create the file in `src/modules/http/`
2. Add `mod` + `pub use` in `src/modules/http/mod.rs`
3. Add to `all_http_modules()` in `src/modules/mod.rs`
4. Add the corresponding variant to the `HttpFinding` enum

**Tip:** Build and test in batches of 2-3 modules at a time.

**Verify:** `cargo run -- modules` lists all 14 HTTP modules + 2 subdomain modules. `cargo clippy` passes.

---

### Step 11: Add Unit Tests

**Goal:** Test module logic in isolation.

For modules with complex body-checking logic, extract the check into a helper function and test it. Since our modules are closures, the easiest approach is to test the helper functions separately.

**Example -- testing DS_Store signature detection:**

Create a helper and test it in the same file:

```rust
fn is_ds_store_file(content: &[u8]) -> bool {
    if content.len() < 8 {
        return false;
    }
    let signature: [u8; 8] = [0x0, 0x0, 0x0, 0x1, 0x42, 0x75, 0x64, 0x31];
    content[..8] == signature
}

pub fn module() -> HttpModule {
    HttpModule {
        // ... use is_ds_store_file inside the closure
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ds_store_detection() {
        let valid = [0x00, 0x00, 0x00, 0x01, 0x42, 0x75, 0x64, 0x31, 0x00, 0x00];
        let invalid = b"not a ds_store file";
        let too_short = [0x00, 0x01];

        assert!(is_ds_store_file(&valid));
        assert!(!is_ds_store_file(invalid));
        assert!(!is_ds_store_file(&too_short));
    }
}
```

**What to test:**

1. `ds_store.rs` -- `is_ds_store_file()` with valid signature, invalid input, and too-short input
2. `git_head.rs` -- `is_head_file()` with `"ref: refs/heads/master"`, `"ref: refs/heads/heroku"`, and random text
3. `git_config.rs` -- regex matching against real git config and non-config text
4. `git_directory.rs` -- `is_git_directory_listing()` with a real listing and random text
5. `directory_listing.rs` -- regex matching against `<title>Index of /images</title>` and non-matching text

**Verify:** `cargo test` -- all tests pass.

---

### Step 12: Final Polish

**Goal:** Clean up, format, and verify everything works.

**Checklist:**

- [ ] `cargo fmt` -- format all code
- [ ] `cargo clippy` -- fix all warnings
- [ ] `cargo build` -- clean compile
- [ ] `cargo test` -- all tests pass
- [ ] `cargo run -- --help` -- shows usage with subcommands
- [ ] `cargo run -- modules` -- lists all 14 HTTP modules + 2 subdomain modules
- [ ] `cargo run -- scan <your-test-domain>` -- runs full scan pipeline
- [ ] Test only against domains you own or have permission to scan

---

## File Structure When Complete

```
ch_04/tricoder/
├── Cargo.toml
└── src/
    ├── main.rs                    # CLI parsing with clap
    ├── cli.rs                     # Scan orchestration pipeline
    ├── error.rs                   # Error enum with From impls
    ├── dns.rs                     # DNS resolver wrapper
    ├── ports.rs                   # Port scanner (from ch_02, updated)
    ├── common_ports.rs            # Port list constant (from ch_02)
    └── modules/
        ├── mod.rs                 # Module structs + registry functions
        ├── subdomains/
        │   ├── mod.rs
        │   ├── crtsh.rs           # crt.sh subdomain module
        │   └── web_archive.rs     # Web Archive subdomain module
        └── http/
            ├── mod.rs
            ├── dotenv.rs
            ├── ds_store.rs
            ├── git_head.rs
            ├── git_config.rs
            ├── git_directory.rs
            ├── directory_listing.rs
            ├── gitlab_open_registrations.rs
            ├── elasticsearch.rs
            ├── etcd.rs
            ├── kibana.rs
            ├── prometheus.rs
            ├── traefik.rs
            ├── cve_2017_9506.rs
            └── cve_2018_7600.rs
```

---

## Quick Reference: The Module Pattern

Every HTTP module follows this pattern:

```rust
use crate::modules::{HttpFinding, HttpModule};

pub fn module() -> HttpModule {
    HttpModule {
        name: "http/my_module",
        description: "Check for ...",
        scan: Box::new(|client, endpoint| Box::pin(async move {
            let url = format!("{}/path", endpoint);
            let res = client.get(&url).send().await?;

            if !res.status().is_success() {
                return Ok(None);
            }

            let body = res.text().await?;
            if body.contains("marker") {
                return Ok(Some(HttpFinding::MyFinding(url)));
            }

            Ok(None)
        })),
    }
}
```

For modules with state (regex):

```rust
pub fn module() -> HttpModule {
    let regex = Regex::new(r"pattern").unwrap();

    HttpModule {
        name: "http/my_module",
        description: "Check for ...",
        scan: Box::new(move |client, endpoint| {
            let regex = regex.clone();
            Box::pin(async move {
                // use regex here
                Ok(None)
            })
        }),
    }
}
```

---

## Glossary

| Term | Definition |
|------|-----------|
| **Closure** | An anonymous function that can capture variables from its enclosing scope |
| **`Box<dyn Fn(...)>`** | A heap-allocated closure with dynamic dispatch -- lets different closures live in the same collection |
| **`Fn` / `FnMut` / `FnOnce`** | The three closure traits: shared access / mutable access / consumes captured values |
| **`move` closure** | Forces the closure to take ownership of captured variables (needed when closure outlives the scope) |
| **`Pin<Box<dyn Future>>`** | A heap-allocated, pinned future -- needed to store async blocks with unknown sizes |
| **`Box::pin(async move { })`** | Creates a boxed, pinned future from an async block |
| **Dynamic dispatch** | Method/function calls resolved at runtime via pointer lookup (vs static dispatch at compile time) |
| **`buffer_unordered(n)`** | Runs up to n async tasks concurrently, yields results as they complete |
| **`for_each_concurrent(n, f)`** | Like buffer_unordered but runs a side-effect function instead of collecting |
| **`Arc<T>`** | Atomic Reference Counting -- shared ownership across threads, cloning is cheap |
| **SSRF** | Server-Side Request Forgery -- tricking a server into making requests to internal resources |
| **RCE** | Remote Code Execution -- running arbitrary code on a target server |
| **CVE** | Common Vulnerabilities and Exposures -- standardized ID for known security bugs |
| **Information disclosure** | Sensitive files/data accessible without authentication |
