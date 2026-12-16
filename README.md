# Web2Rust

Web2Rust is an open-source compiler project for reconstructing supported web application interfaces as native Windows applications written in Rust. The project does not execute source projects and does not embed Chromium, Electron, Node.js, or a JavaScript engine in generated applications.

## Current milestone

The workspace now has a real HTML-to-native project-generation path:

1. `scanner` inventories project files without executing them, with file and byte limits.
2. `parsers` parses HTML5 and CSS into the shared IR. It recognizes a deliberately small set of structural and text elements.
3. `ir` records application metadata, a component tree, state and event graph containers, dependencies, and diagnostics.
4. `codegen` emits Rust using native WinUI 3 controls through Microsoft's preview `windows-reactor` crate.
5. `web2rust-cli` exposes `scan`, `convert`, and a Windows-only `build` command.

The initial native subset renders `main`, `section`, `article`, `div`, `header`, `footer`, `nav`, `h1`-`h3`, `p`, `span`, `label`, `button`, text, and `font-size: Npx`. Other elements and styles produce diagnostics. JavaScript is never executed or emitted; script code and inline event handlers are recorded as unsupported. The generated button is therefore visual only until a compatible event translation is implemented.

## Coverage-driven optimization

The goal is to account for every scanned file, not maximize a raw conversion count. `conversion-report.json` records each file as translated, partially translated, copied, unsupported, or pending, with a reason. The current pipeline translates the selected HTML entry only in part, partially translates linked CSS, and explicitly marks scripts, manifests, secondary pages, and assets that are not yet migrated. It does not claim that pending assets have been copied or that unsupported behavior was preserved.

Later optimization work should measure RAM, executable size, and startup time against a baseline while checking functional behavior. File coverage alone is not proof of lower resource use or equivalence.

## Workspace structure

```text
web2rust/
├── Cargo.toml
├── examples/counter/       # Input fixture; click behavior is intentionally reported unsupported
└── crates/
    ├── web2rust-cli/       # scan, convert, build commands
    ├── web2rust-gui/       # future desktop front end
    ├── scanner/            # bounded project inventory
    ├── extractor/          # future asset and metadata extraction
    ├── analyzer/           # future compatibility analysis
    ├── parsers/            # HTML5 and CSS adapters
    ├── ir/                 # component/state/event/style/dependency model
    ├── translators/        # future IR to native behavior
    ├── codegen/            # Rust source generation via Rust tokens
    ├── native-runtime/     # future runtime abstractions
    ├── electron-compat/    # future explicit Electron API equivalents
    ├── validator/          # future behavior and unsupported-feature checks
    └── builder/            # future packaging orchestration
```

## Build the compiler

Install Rust 1.85 or newer. From the repository root:

```sh
cargo check --workspace
cargo run -p web2rust-cli -- scan examples/counter
cargo run -p web2rust-cli -- convert examples/counter --out /tmp/web2rust-counter
```

`convert` requires an empty output directory and writes a standalone Cargo project with `Cargo.toml`, `src/main.rs`, and `conversion-report.json`. It reads only local stylesheets linked from the HTML entry file. Remote stylesheets are reported as unresolved and are not fetched.

On Windows 10/11, install Rust and the Windows App Runtime, then build the generated application with:

```powershell
cargo run -p web2rust-cli -- build examples/counter --out $env:TEMP\web2rust-counter
```

The build command compiles the generated Rust project; it does not launch the resulting application. The generated app currently expects the Windows App Runtime 2.6.4 framework package to be installed. Self-contained runtime packaging is not implemented.

## Technical risks

- JavaScript behavior needs semantic analysis and a conservative translator. Syntax-only rewriting would break state and side effects.
- The CSS parser can understand syntax that the native backend cannot reproduce. The backend must keep the supported property and layout subset explicit.
- `windows-reactor` is a preview API and can change. Its WinUI 3 application needs the Windows App Runtime, so this path must be pinned and validated on Windows before claiming stable releases.
- This host was macOS. The Rust workspace compiles here, but the generated WinUI application and Windows executable cannot be built or run here.
- The `Counter` fixture currently demonstrates diagnostics for unsupported JavaScript; it does not yet behave as a counter.

## Roadmap

1. Finish semantic HTML/CSS extraction and deterministic diagnostics.
2. Add SWC-based JavaScript parsing and translate a small, explicit state/event subset.
3. Make the counter's native button update native state, then add Todo and Calculator fixtures.
4. Validate generated projects on Windows and add behavioral equivalence checks before expanding coverage.
5. Add framework adapters, Electron compatibility, GUI, and packaging only as each capability can be validated.
