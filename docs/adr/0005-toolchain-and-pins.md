# 0005. The toolchain and what is pinned

Status: accepted on 2026-12-23.

## Context

Kerf builds on Linux through Nix and on Windows and macOS through rustup. Three things in the stack move fast and break when they drift apart: the Rust compiler, the egui family with the wgpu and winit versions it is built on, and Manifold, whose Rust wrapper calls it through hand-written declarations for one exact version.

The research before the build ran on NixOS 26.05. That release reaches end of life on 2026-12-31. A program built on 26.11 loads a 26.05 system's graphics drivers; the reverse fails for LLVM-based drivers.

## Decision

- **nixpkgs is pinned to `nixos-26.11`** in `flake.lock`, and crane to tag `v0.24.0`. The flake has outputs for `x86_64-linux` only; Windows and macOS are built by CI through rustup and the same `just` recipes.
- **Rust is the compiler that nixpkgs ships.** `rust-toolchain.toml` names the same version for rustup, and the `toolchain` flake check fails if the two differ. The workspace's `rust-version` is that release, and the edition is 2024.
- **`Cargo.lock` is committed and every command passes `--locked`.**
- **The egui family is pinned exactly** (`=0.38.1`), and wgpu and winit are the versions it uses (30 and 0.30), although wgpu 31 exists. `deny.toml` fails the build if a second version of wgpu, egui or winit appears.
- **Manifold is 4.0.0 exactly**, with `manifold3d = "=0.5.1"`. nixpkgs ships 3.5.x, so `nix/manifold.nix` builds 4.0.0 as a static library with the flags the crate's own build script uses. A test in `kerf-geom` asserts the linked version, because the build cannot.
- **Build output stays out of the source folder**, which is synchronised between machines: the dev shell points `CARGO_TARGET_DIR` at a folder under `~/.cache/kerf/` that is named by the checkout's path, so two checkouts never share one, and the Nix recipes leave no `result` link.

Versions resolved by the lock files on 2026-12-23:

| Item | Version |
| --- | --- |
| nixpkgs | `1fbe61b5b2777efca71359c92e61e1a638760997` (nixos-26.11, 2026-12-20) |
| crane | `692f7e9ef2ece8125b466f66f2af532b3edaed0d` (v0.24.0) |
| rustc, clippy, rustfmt | 1.99.1 |
| gcc | 16.2.0 |
| glibc | 2.44 |
| Mesa (software Vulkan driver for tests) | 26.3.2 |
| OpenCASCADE | 7.9.3 |
| Manifold | 4.0.0, built by the flake (nixpkgs has 3.5.5) |
| FreeCAD (STEP check only) | 1.1.4 |
| just | 1.59.0 |
| cargo-deny | 0.21.0 |
| cmake | 4.5.0 |
| eframe, egui, egui-wgpu, egui_kittest | 0.38.1 |
| wgpu | 30.0.2 |
| winit | 0.30.13 |
| boolmesh (tests only) | 0.2.3 |
| cxx | 1.0.206 |

## Consequences

- Moving nixpkgs forward can change the compiler. The `toolchain` check then fails until `rust-toolchain.toml` and `rust-version` follow, which is the point.
- Moving egui means moving wgpu and winit with it, in one change.
- Moving the `manifold3d` crate means moving `nix/manifold.nix` to the Manifold version that crate names, in the same change.
- Any change to a `Cargo.toml` rebuilds every dependency in the Nix build (about 15 minutes on the development machine).
- cargo decides what to rebuild from file times. A file that arrives through synchronisation with a time older than the last build is not rebuilt; `cargo clean -p <crate>` fixes a stale result.
