<div align="center">

# Byle

> **Preview:** Byle is under active development. Some language features,
> standard-library modules and package workflows remain
> experimental or incompletely tested. The feature summaries below are not a
> compatibility or safety guarantee; consult the language reference and test
> status before using Byle for production workloads.

> **macOS signing:** preview bundles are ad-hoc signed, not Developer ID signed
> or Apple-notarized. The installer clears quarantine to run the compiler; this
> is not a Gatekeeper trust check. Install only a release you trust.

**A compiled, statically-typed language for backend systems and CLI tools.**

Readable like Python · Typed like Rust · Simple like Go · **Fast like C**

[![License: MIT](https://img.shields.io/badge/license-MIT-6C3FC5?style=for-the-badge)](LICENSE)
[![Release](https://img.shields.io/badge/release-preview-6C3FC5?style=for-the-badge)](https://github.com/byral-bo/byle/releases)
[![Preview target](https://img.shields.io/badge/preview%20target-macOS%20ARM64-6C3FC5?style=for-the-badge)](#install)
[![Built with Rust](https://img.shields.io/badge/built%20with-Rust-6C3FC5?style=for-the-badge)](https://www.rust-lang.org)

</div>

---

## Install

The GitHub repository currently has no published release bundles, so the
one-command installers cannot install a released version yet. Build from
source using [BUILD.md](BUILD.md) until the first preview release is published.

### Compiler (`by`)

**macOS ARM64**

```bash
curl -fsSL https://raw.githubusercontent.com/byral-bo/byle/main/scripts/install.sh | sh
```

> The first 0.x preview targets macOS ARM64. Linux bundles are planned for a
> later release after target validation.

Linux and Windows bundles are planned for later releases after target
validation. The Windows installer is documented in
[`docs/02-getting-started/installation.md`](docs/02-getting-started/installation.md).

**Direct downloads**

| Platform | Arch | Download |
| :--- | :--- | :--- |
| **macOS** | ARM64 | First 0.x preview target |
| Linux / Windows | ARM64 / x64 | Planned after target validation |

> There is no macOS Intel (x64) target. Use Apple Silicon (ARM64).

Editor integration lives in the separate `byle-vscode` project.

---

## Why Byle?

Byle compiles directly to **native machine code** via LLVM. You get the ergonomics of a high-level language with the performance of C — without garbage collection pauses, without a heavyweight runtime, and without giving up type safety.

- **Native compilation** — the compiler uses LLVM to produce native code; performance depends on workload and has not been independently validated as a general claim.
- **Statically typed** — deep type system: `?` optional, `!` fallible, `^` mutable, `&` borrow
- **Growing standard library** — includes runtime-backed modules, with API coverage and platform validation varying by module.
- **Packages** — install and reuse libs with `by add`
- **Ownership-oriented** — Byle has borrow/ownership analysis; its safety guarantees and edge-case coverage are still being validated.

---

## Quick Start

```bash
# Create a project and run it
by new myapp && cd myapp
by run
```

Or compile a single file straight to a native binary:

```bash
echo 'print("Hello from Byle!")' > hello.by
by run hello.by
by build hello.by && ./hello   # native binary
```

---

## Hello, Byle

```byle
print("Hello, World!")
```

### Variables — immutable by default, mutable with `^`

```byle
name = "Byle"          # immutable (default)
count: ^i32 = 0        # mutable
count += 1
```

### Fallible results with `T!` and `!`

```byle
fn divide(a: i32, b: i32) i32!:
    if b == 0:
        return error("division by zero")
    return ok(a / b)

fn double_division(a: i32, b: i32) i32!:
    value = divide(a, b)!
    return ok(value * 2)
```

### Optional values with `T?` and `none`

```byle
struct User:
    id: i32

fn find_user(id: i32) User?:
    if id < 0:
        return none
    return User{id: id}

user = find_user(1)
match user:
    some(value): print(value.id.to_str())
    none: print("missing")
```

### Orthogonal types

```byle
x: i32            # primitive
x: i32?           # optional
x: i32!           # fallible (Result)
x: ^i32           # mutable
x: &str           # borrow
x: ^&[i32]!       # mutable borrow of a list, may error
```

### Collections

```byle
items = [1, 2, 3]                    # list [i32]
nums: ^set<i32> = set{1, 2, 3}
dict = {"name": "byle", "version": "1"} # dict {str: str}
```

---

## Performance

Byle compiles programs to native machine code through LLVM. There is no
reproducible benchmark suite for the current preview, so this page makes no
comparative performance claim. The existing
[benchmark notes](docs/11-project/benchmarks.md) describe historical `v0.6.0`
measurements and are not evidence for `v0.9.3`.

---

## Packages

The standard library ships with the language. Install extra libraries with `by add`:

```bash
by add http        # HTTP client/server
by add postgres    # PostgreSQL
by add sqlite      # SQLite
by add env         # .env loader
```

| Package | Description |
| :------- | :---------- |
| [`http`](docs/packages/http.md) | HTTP client and server |
| [`postgres`](docs/packages/postgres.md) | PostgreSQL driver |
| [`sqlite`](docs/packages/sqlite.md) | SQLite driver |
| [`env`](docs/packages/env.md) | .env loader |

```byle
use std.http
use std.json
use http.server.*
```

---

## Commands

```bash
by new <project>      # create new project
by run <file.by>      # compile and run
by build <file.by>    # compile to native binary
by check <file.by>    # parse, type-check, lower MIR and validate ownership; no binary
by parse <file.by>    # dump AST
by mir <file.by>      # dump MIR
by fmt <file.by>      # format source
by test               # run project tests
by add <package>      # install a package
```

---

## Documentation

| Resource | Location |
| :------- | :------- |
| Language Syntax | `docs/03-language/syntax/` |
| Type System | `docs/09-specification/type-system.md` |
| Collections | `docs/03-language/syntax/collections.md` |
| Modules & Imports | `docs/03-language/syntax/modules.md` |
| Syntax Reference | `docs/15-byle-syntax-reference.md` |
| VS Code Extension | Separate `byle-vscode` project |
| Benchmarks | `docs/11-project/benchmarks.md` |
| Roadmap | `docs/11-project/roadmap.md` |

---

## Build from Source

Requires **LLVM 18** and **Rust 1.88+** to build the compiler from this locked
workspace.

```bash
# Linux (Debian/Ubuntu)
sudo apt install llvm-18-dev libpolly-18-dev libzstd-dev

# macOS
brew install llvm@18
export LLVM_SYS_181_PREFIX=$(brew --prefix llvm@18)

# Windows (PowerShell as Admin)
choco install llvm --version=18.1.8
$env:LLVM_SYS_181_PREFIX = "C:\Program Files\LLVM"

# Build
git clone https://github.com/byral-bo/byle.git
cd byle
cargo build --release -p byc_runtime --locked
cargo build --release --bin by
```

---

## License

[MIT](LICENSE) — Copyright (c) 2026 [Kynera](https://github.com/IT-KYNERA)
