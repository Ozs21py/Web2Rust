use ir::{FileAccounting, FileDisposition};
use scanner::{scan, FileKind, ScanOptions};
use std::{
    env, fs,
    path::{Path, PathBuf},
};
fn quote(s: &str) -> String {
    format!(
        "\"{}\"",
        s.chars()
            .flat_map(|c| match c {
                '"' => "\\\"".chars().collect::<Vec<_>>(),
                '\\' => "\\\\".chars().collect(),
                '\n' => "\\n".chars().collect(),
                '\r' => "\\r".chars().collect(),
                '\t' => "\\t".chars().collect(),
                c if c.is_control() => format!("\\u{:04x}", c as u32).chars().collect(),
                c => vec![c],
            })
            .collect::<String>()
    )
}
fn main() {
    if let Err(message) = run() {
        eprintln!("web2rust: {message}");
        std::process::exit(1);
    }
}
fn run() -> Result<(), String> {
    let mut args = env::args().skip(1);
    let command = args.next().ok_or_else(usage)?;
    let root = PathBuf::from(args.next().ok_or_else(usage)?);
    let report = scan(&root, &ScanOptions::default()).map_err(|e| e.to_string())?;
    match command.as_str() {
        "scan" => {
            if args.next().is_some() {
                return Err(usage());
            }
            print_scan(&report);
        }
        "convert" | "build" => {
            let build = command == "build";
            let flag = args.next().ok_or_else(usage)?;
            if flag != "--out" {
                return Err(usage());
            }
            let output = PathBuf::from(args.next().ok_or_else(usage)?);
            if args.next().is_some() {
                return Err(usage());
            }
            convert(&report, &output)?;
            if build {
                if !cfg!(target_os = "windows") {
                    return Err("native WinUI 3 builds require Windows 10/11 with Rust and the Windows App Runtime; conversion can still run on this host".into());
                }
                let status = std::process::Command::new("cargo")
                    .arg("build")
                    .arg("--release")
                    .current_dir(&output)
                    .status()
                    .map_err(|e| format!("could not start Cargo: {e}"))?;
                if !status.success() {
                    return Err(format!("generated project build failed with {status}"));
                }
                println!(
                    "Native executable created under {}/target/release",
                    output.display()
                );
            }
        }
        _ => return Err(usage()),
    }
    Ok(())
}
fn usage() -> String {
    "Usage:\n  web2rust scan <project-directory>\n  web2rust convert <project-directory> --out <empty-output-directory>\n  web2rust build <project-directory> --out <empty-output-directory> (Windows only)".into()
}
fn print_scan(r: &scanner::ScanReport) {
    let files = r
        .files
        .iter()
        .map(|f| {
            format!(
                "{{\"path\":{},\"kind\":{},\"bytes\":{}}}",
                quote(&f.path),
                quote(match f.kind {
                    FileKind::Html => "html",
                    FileKind::Css => "css",
                    FileKind::JavaScript => "javascript",
                    FileKind::TypeScript => "typescript",
                    FileKind::Json => "json",
                    FileKind::Other => "other",
                }),
                f.bytes
            )
        })
        .collect::<Vec<_>>()
        .join(",");
    let deps = r
        .dependencies
        .iter()
        .map(|d| quote(&d.name))
        .collect::<Vec<_>>()
        .join(",");
    let warnings = r
        .warnings
        .iter()
        .map(|w| quote(w))
        .collect::<Vec<_>>()
        .join(",");
    let s = &r.signals;
    println!("{{\"root\":{},\"files\":[{}],\"dependencies\":[{}],\"signals\":{{\"electron\":{},\"react\":{},\"vue\":{},\"html\":{},\"css\":{},\"javascript\":{},\"typescript\":{}}},\"warnings\":[{}],\"truncated\":{}}}", quote(&r.root), files, deps, s.electron, s.react, s.vue, s.html, s.css, s.javascript, s.typescript, warnings, r.truncated);
}
fn convert(scan: &scanner::ScanReport, output: &Path) -> Result<(), String> {
    if output.exists()
        && fs::read_dir(output)
            .map_err(|e| e.to_string())?
            .next()
            .is_some()
    {
        return Err(format!(
            "output directory is not empty: {}",
            output.display()
        ));
    }
    let html_entry = scan
        .files
        .iter()
        .find(|f| f.path.eq_ignore_ascii_case("index.html"))
        .or_else(|| scan.files.iter().find(|f| f.kind == FileKind::Html))
        .ok_or_else(|| "no HTML entry file was found".to_string())?;
    let root = Path::new(&scan.root);
    let html_path = root.join(&html_entry.path);
    let html =
        fs::read_to_string(&html_path).map_err(|e| format!("{}: {e}", html_path.display()))?;
    let mut styles = Vec::new();
    for href in parsers::stylesheet_links(&html) {
        if href.starts_with("//") || href.contains(":") {
            continue;
        }
        let clean_href = href.split(['?', '#']).next().unwrap_or(&href);
        let candidate = html_path.parent().unwrap_or(root).join(clean_href);
        let Ok(path) = candidate.canonicalize() else {
            continue;
        };
        if !path.starts_with(root) || !path.is_file() {
            continue;
        }
        let relative = path
            .strip_prefix(root)
            .unwrap_or(&path)
            .to_string_lossy()
            .replace('\\', "/");
        let css = fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        styles.push((relative, css));
    }
    let name = root
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("web2rust-app");
    let mut app =
        parsers::parse_html(name, &html_entry.path, &html, &styles).map_err(|e| e.to_string())?;
    app.file_accounting = scan.files.iter().map(|file| {
        let (kind, disposition, reason) = match file.kind {
            FileKind::Html if file.path == html_entry.path => ("html", FileDisposition::PartiallyTranslated, "entry HTML is lowered to the supported native component subset"),
            FileKind::Html => ("html", FileDisposition::Pending, "additional HTML documents are inventoried but not yet connected to the entry UI"),
            FileKind::Css if styles.iter().any(|(path, _)| path == &file.path) => ("css", FileDisposition::PartiallyTranslated, "linked stylesheet rules are parsed; unsupported selectors and properties are reported"),
            FileKind::Css => ("css", FileDisposition::Pending, "stylesheet is not linked from the selected HTML entry"),
            FileKind::JavaScript | FileKind::TypeScript => (if file.kind == FileKind::JavaScript { "javascript" } else { "typescript" }, FileDisposition::Unsupported, "source is inventoried but behavior is not translated in this milestone"),
            FileKind::Json => ("json", FileDisposition::Pending, "manifest data is inventoried; dependency and configuration semantics are not migrated"),
            FileKind::Other => ("asset", FileDisposition::Pending, "resource is inventoried but not yet copied or wired into the generated UI"),
        };
        FileAccounting { path: file.path.clone(), kind: kind.into(), disposition, reason: reason.into() }
    }).collect();
    let generated = codegen::generate(&app)?;
    for diagnostic in &generated.diagnostics {
        eprintln!(
            "{:?} [{}] {}",
            diagnostic.severity, diagnostic.code, diagnostic.message
        );
    }
    codegen::write_project(&generated, output)?;
    println!(
        "Generated {} native Rust project files at {}",
        generated.files.len(),
        output.display()
    );
    println!("The output uses native WinUI 3 and contains no embedded Chromium or JavaScript runtime. JavaScript handlers remain unsupported and are listed in conversion-report.json.");
    Ok(())
}
