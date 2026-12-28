# Install

You build the compiler from source and get a binary that you can run from anywhere. The binary is called `plc`. On Windows you can download it instead, see [Windows](#windows).

The build needs Rust and a full LLVM installation. `plc` also needs a linker on the system to produce executables and shared objects. Use the compiler driver of the system: `cc` on Linux, and `clang` on macOS and Windows.

> [!NOTE]
> The LLVM installation must match the major version that the compiler is built against. This is LLVM 21. LLVM gives no API compatibility between major versions, so another version does not link.

Follow the section for your system, and then build. The dev container brings everything with it.


## Dev container

A [dev container](https://containers.dev/) is the shortest way to a complete environment. Open the repository in [VS Code](https://code.visualstudio.com/docs/devcontainers/containers) and choose "Reopen in Container". The container is defined in `.devcontainer/` and is based on Ubuntu 26.04.

The container runs with a read-only root filesystem and without `sudo`. The workspace is mounted at `/workspace`. The home directory and the `target/` directory live on named volumes, so builds and tools installed with `cargo install` survive a rebuild of the container.


## Ubuntu 26.04

Ubuntu 26.04 ships LLVM 21 in its own package archive, so the LLVM apt repository is not necessary:

```bash
# Install the prerequisites
sudo apt install build-essential clang lld zlib1g-dev libzstd-dev llvm-21-dev llvm-21-tools libpolly-21-dev

# Install Rust, see https://rust-lang.org/tools/install/
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh

# lit is shipped with llvm-21-tools, make it available as `lit`
sudo ln -s /usr/lib/llvm-21/bin/lit /usr/local/bin/lit
```


## Ubuntu 24.04

```bash
# Install the prerequisites
sudo apt install lsb-release wget software-properties-common gnupg build-essential zlib1g-dev libzstd-dev lld clang

# Install Rust, see https://rust-lang.org/tools/install/
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh

# Install LLVM 21, see https://apt.llvm.org/
wget https://apt.llvm.org/llvm.sh
chmod +x llvm.sh
sudo ./llvm.sh 21 && sudo apt install libpolly-21-dev

# Install uv, see https://docs.astral.sh/uv/getting-started/installation/
# (only necessary to run the test suite)
curl -LsSf https://astral.sh/uv/install.sh | sh
source $HOME/.local/bin/env
uv tool install lit
```


## Debian Trixie

Use the instructions for Ubuntu 24.04, but remove `software-properties-common`, which Debian does not have.


## macOS

Install the [Xcode Command Line Tools](https://developer.apple.com/downloads/) and the LLVM toolchain with [Homebrew](https://brew.sh):

```bash
brew install llvm@21 lld gnu-getopt lit
```

Then put the Homebrew binaries in your `PATH`:

```bash
echo 'export PATH="/opt/homebrew/opt/llvm@21/bin:$PATH"' >> ~/.zprofile
echo 'export PATH="/opt/homebrew/opt/gnu-getopt/bin:$PATH"' >> ~/.zprofile
```

The `lit` test suite expects `FileCheck-21`. If it is not there, make a symbolic link:

```bash
ln -svf /opt/homebrew/opt/llvm@21/bin/FileCheck /opt/homebrew/opt/llvm@21/bin/FileCheck-21
```


## Windows

The [releases page](https://github.com/PLC-lang/rusty/releases) publishes `plc.exe` together with `iec61131std.lib` and `iec61131std.dll`, the two parts of the standard library. Put them into a directory of your `PATH`. LLVM is inside the binary, so this way needs neither Rust nor LLVM, and you can go straight to [Verify the installation](#verify-the-installation).

Build from source when you want to work on the compiler itself. Install [Rust](https://www.rust-lang.org/tools/install) and the matching LLVM build from the [llvm-package-windows releases](https://github.com/PLC-lang/llvm-package-windows/releases). Extract it and add its `bin/` directory to your `PATH`.

Rust needs the C++ build tools. A full Visual Studio installation gives them, but the [build tools alone](https://aka.ms/vs/stable/vs_BuildTools.exe) are smaller and faster to install.


## Pre-release builds

Every build of the `master` branch is published as the [`snapshot` pre-release](https://github.com/PLC-lang/rusty/releases/tag/snapshot), with the same files as a release. Each new build replaces it. Use it to try a change before the next release; it is not a stable release.

The version of such a build is the next version with a `-dev.<time>` suffix, where `<time>` is the UTC time of the commit, for example `2.0.0-dev.20261228094710`. Some builds are also published under a tag of their own, such as `v2.0.0-dev.20261228094710`. These pre-releases stay, so a script can depend on them.

The Debian packages of such a build have the version `2.0.0~dev.<time>-1`. This version is lower than `2.0.0-1`, so the release replaces the pre-release on an upgrade.


## Build

```bash
cargo build --release
```

The binary is written to `target/release/plc`. Put that directory into your `PATH`, or copy the binary into a directory that is in it already.

The standard library is a second artifact, and the build script builds and collects it:

```bash
./scripts/build.sh --build --release --package
```

This writes the static and the shared library into `output/lib`, and the declaration files of the standard functions into `output/include`. The programs of the next two chapters do not need it. [Linking and Libraries](../building/linking.md) shows how to link it when you call a standard function.


## Verify the installation

```bash
plc --version
```

The command prints the version, the git branch, the commit hash, the build time, and the Rust toolchain of the binary:

```
plc 1.1.0-dev
branch:master
commit_hash:f17338dd2ef
build_time:2026-09-29 17:09:25 +02:00
build_env:rustc 1.90.0 (1159e78c4 2025-09-14),1.90-x86_64-unknown-linux-gnu
```

`plc -V` prints the first line only.


## What's next

The compiler is ready. Write your first program in the [next chapter](hello-world.md).
