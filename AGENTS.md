# Codex development guide

## Project

Bermuda is a native desktop Go research and study application. It organises
evidence from professional and personal SGF collections; optional KataGo
analysis provides a separate source of estimates for the player to investigate.

The Cargo workspace has two packages: the root `bermuda` Rust library and CLI,
which own domain and database behaviour, and `bermuda-qt`, the Qt 6/QML desktop
client built with CXX-Qt and KDE Kirigami. Keep core behaviour in the library;
front ends should call its APIs and handle presentation.

## Source of guidance

- [README.md](README.md): purpose, features, and usage.
- [docs/architecture.md](docs/architecture.md): boundaries, domain model, and
  service responsibilities.
- [docs/application-design.md](docs/application-design.md): UI principles and
  interaction direction.
- [docs/bermuda-workplan.md](docs/bermuda-workplan.md): canonical project-wide
  priorities and current workflow. Read its latest dated update and check
  current status before choosing work; older sections may be historical.
- [docs/workplan-status.md](docs/workplan-status.md): historical status and
  context; the current workplan takes precedence.
- [docs/building-on-linux.md](docs/building-on-linux.md): dependencies and
  platform build instructions.

Subsystem documents are listed in the workplan's Documentation map. Consult
the relevant design document before changing that subsystem.

## Build and checks

Run from the repository root, after dependencies described in the Linux build
guide are available:

```bash
cargo run --release -p bermuda-qt  # build and launch desktop app
cargo run -- --help                # CLI help
cargo fmt --all --check            # formatting check
cargo test                         # workspace tests
cargo check -p bermuda-qt          # desktop package compile check
```

The desktop build needs the Qt/CXX-Qt and Kirigami development environment.
Linux is the tested and supported platform; do not infer support for other
platforms from the build configuration.

## Established conventions

- Preserve the library-first boundary: keep database, replay, search, and
  statistical logic out of the CLI and UI. Do not make the GUI parse
  human-oriented CLI output.
- Keep source evidence, personal-game evidence, and KataGo estimates distinct.
  Preserve imported provenance and treat derived indexes as rebuildable.
- Prefer correctness, clear ownership, stable interfaces, and measured need
  over speculative optimization or hidden strategic heuristics.
- Evolve the existing Qt/Kirigami interface incrementally. Keep the board
  central, controls clear and responsive, and layouts usable across window
  sizes, font settings, themes, and keyboard navigation. Do not rely on colour
  alone to convey meaning; long-running work should not freeze the UI.
- Follow the relevant design document and current workplan for subsystem
  details; avoid duplicating them here.

## Scope and repository care

Keep each change focused on the user's requested task. Do not add unrelated
cleanup, features, or broad refactors. Preserve existing user data and
behaviour unless the requested change requires otherwise. Do not commit or
push changes without the user's explicit approval.

## QML validation

On openSUSE use `qmllint6` for QML validation.
The unqualified `qmllint` invokes Qt 5 and is unsuitable for Bermuda.
If necessary, use `/usr/lib64/qt6/bin/qmllint`.
