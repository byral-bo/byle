# Installation

> How to install Byle. The first 0.x preview will target macOS ARM64;
> other targets will be offered after validation.

## Requirements

**No external dependencies needed.** The `by` binary is self-contained — it does NOT require LLVM, Rust, or any runtime libraries to run.

LLVM 18 + Rust are only needed to **build** the compiler from source.

## Quick Install (one command)

The `byral-bo/byle` repository currently has no published release bundles.
These installer commands become usable once a release includes each archive
and its `.sha256` checksum; until then, use the build-from-source steps below.

### macOS ARM64 (first 0.x preview target)

```bash
curl -fsSL https://raw.githubusercontent.com/byral-bo/byle/main/scripts/install.sh | sh
```

### Linux and Windows

Linux and Windows bundles are not included in the first 0.x preview. Their
builds and runtime behavior will be validated before distribution.
The Windows installer command will be available with a Windows release:

```powershell
iwr -Uri "https://raw.githubusercontent.com/byral-bo/byle/main/scripts/install.ps1" | iex
```

When a platform bundle is published, its installer:
1. Detect OS + architecture automatically
2. Download the correct bundle from GitHub Releases
3. Verify SHA-256 checksum
4. Install `by` binary
5. Configure PATH automatically

---

## Build from Source

Only needed if you want to modify the compiler. Requires **LLVM 18** and
**Rust 1.88+**, the minimum declared by the workspace and its locked
dependencies.

### Install LLVM 18

**macOS:**
```bash
brew install llvm@18
export LLVM_SYS_181_PREFIX=$(brew --prefix llvm@18)
```

**Linux (Debian/Ubuntu):**
```bash
sudo apt install llvm-18-dev libpolly-18-dev libzstd-dev
```

**Windows (PowerShell as Admin):**
```powershell
choco install llvm --version=18.1.8
$env:LLVM_SYS_181_PREFIX = "C:\Program Files\LLVM"
```

### Build

```bash
git clone https://github.com/byral-bo/byle.git
cd byle
cargo build --release -p byc_runtime --locked
cargo build --release --bin by

# Binary at: target/release/by (or by.exe on Windows)
```

---

## Verify Installation

```bash
by --version    # Should show v0.9.3
by check --help # Should show help
by run examples/hello.by  # Should print "Hello, World!"
```

---

## Environment Variables

| Variable | Description |
|----------|-------------|
| `LLVM_SYS_181_PREFIX` | Path to LLVM 18 (only for building from source) |
| `BY_VERSION` | Version to install (for install scripts) |
| `BY_PREFIX` | Custom install directory |

---

## See also

- `first-program.md` — First program
- `build.md` — Building projects
- `testing.md` — Writing and running tests
