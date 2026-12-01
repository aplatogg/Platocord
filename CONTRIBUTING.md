# Contributing to Platocord

Thank you for contributing to Platocord. Follow these guidelines to keep changes clean, focused, and easy to verify.

## Branch and Pull Request Workflow
- Fork the repository and create a descriptive branch from `main` (e.g., `fix/discord-pipe-timeout`, `feat/taskbar-controls`).
- Keep pull requests focused on a single fix or feature. Avoid mixing unrelated refactors or formatting churn with functional changes.
- Provide a clear description of what changed, why, and which local checks passed.

## Development Setup
Platocord targets **Windows 11** using Tauri 2 + WebView2:
- **Rust**: Stable toolchain (`x86_64-pc-windows-msvc`) with `cargo` and `clippy`.
- **Node.js & pnpm**: Node.js 22+ and `pnpm` for `web/app` and `web/extension`.
- **JDK 17**: Required only if modifying `shared/` (Kotlin Multiplatform bridge exported via `:shared:exportWeb`).
- **Build Tools**: Visual Studio Build Tools (MSVC) and WebView2 Runtime (pre-installed on Windows 11).

## Build and Test Commands
Run from the repository root:

Web player build:
```powershell
pnpm --dir web/app run build
```

Rust unit tests and upstream contract tests:
```powershell
$env:CARGO_BUILD_JOBS = "4"
cargo test --manifest-path windows/src-tauri/Cargo.toml
```

Rust lint (must pass with zero warnings):
```powershell
$env:CARGO_BUILD_JOBS = "4"
cargo clippy --manifest-path windows/src-tauri/Cargo.toml --all-targets -- -D warnings
```

Shared KMP web export (when touching `shared/`):
```powershell
.\gradlew.bat :shared:exportWeb
```

## Code Quality
- Keep Rust changes modular, idiomatic, and covered by unit tests where pure logic applies.
- Keep `windows/src-tauri/src/upstream.rs` contract tests green whenever modifying `web/app` or `web/extension` integration points.
- Never commit secrets, personal tokens, or user data.

## Licensing
Platocord is licensed under the **GNU General Public License v3.0 (GPLv3)**. All contributions and dependencies must remain compatible with GPLv3.
