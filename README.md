# Web2Rust

An open-source compiler project exploring semantic reconstruction of web applications as native Windows software. The long-term goal is to remove Chromium, Electron, and Node.js from the produced runtime wherever behavior can be reproduced safely.

## Phase 1: foundation and scanner

The workspace is split into crates so parsing, IR, translation, native runtime, compatibility, validation, and build orchestration can evolve behind explicit boundaries. The current executable is a working, read-only source inventory tool; it does not yet claim to parse HTML/JS semantics or convert an application.

```text
web2rust/
├── Cargo.toml
└── crates/
    ├── web2rust-cli/       # command-line entry point
    ├── web2rust-gui/       # future desktop front end
    ├── scanner/            # Phase 1: bounded project inventory
    ├── extractor/          # asset and metadata extraction
    ├── analyzer/           # compatibility analysis
    ├── parsers/            # SWC, Tree-sitter, html5ever, cssparser adapters
    ├── ir/                 # component/state/event/style/dependency graphs
    ├── translators/        # IR to native behavior
    ├── codegen/            # Rust source generation
    ├── native-runtime/     # native Windows controls and event loop
    ├── electron-compat/    # explicit supported API implementations
    ├── validator/          # equivalence and unsupported-feature reports
    └── builder/            # Windows application packaging
```

## Environment and requirements

The development environment used for this initial scaffold has Git, Node.js, and Python, but no `rustc`, `cargo`, or installed Rust targets. Install the Rust toolchain before building. Native Windows executable generation and WinUI 3 validation require Windows 10/11 with the corresponding Windows SDK and toolchain; they cannot be validated on this host.

## Use

```sh
cargo run -p web2rust-cli -- scan ./path/to/web-project
```

The command prints a JSON inventory of source files, file types, basic framework signals, dependency names from `package.json`, warnings, and whether a safety limit truncated the scan. It never executes project code. It skips symlinks, hidden paths, and common vendor/build directories, and applies file-count and byte limits.

## Scope and known limits

- Framework signals are heuristic; package text matching is not a semantic package manifest parser.
- The scanner reports file inventory only. It does not interpret syntax, styles, runtime behavior, or compatibility.
- `package.json` dependency names are collected with a small dependency-free reader and versions are not reported yet.
- Unsupported behavior must be surfaced explicitly by later analysis and validation stages; no silent feature dropping is acceptable.
- MVP conversion will proceed incrementally: HTML/CSS structure, controls and click events, IR, Rust generation, then native Windows build and behavior checks.

## Design risks to resolve in later phases

1. JavaScript behavior cannot be translated safely through syntax substitution. The IR needs explicit state, event, and side-effect semantics.
2. Web layout and CSS have no direct one-to-one mapping to WinUI controls; define a declared supported subset and report the rest.
3. Electron APIs expose operating-system and process behavior. Each compatibility shim needs a documented contract and unsupported cases.
4. Functional equivalence is difficult to establish automatically; keep generated diagnostics and repeatable fixtures alongside each translation rule.
5. The generated app must not bundle a browser or JavaScript engine as a shortcut, and must not run input projects during analysis.
