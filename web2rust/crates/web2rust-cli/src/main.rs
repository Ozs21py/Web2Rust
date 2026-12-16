use scanner::{scan, FileKind, ScanOptions};
use std::{env, path::Path};
fn quote(s: &str) -> String { format!("\"{}\"", s.chars().flat_map(|c| match c { '"' => "\\\"".chars().collect::<Vec<_>>(), '\\' => "\\\\".chars().collect(), '\n' => "\\n".chars().collect(), '\r' => "\\r".chars().collect(), '\t' => "\\t".chars().collect(), c if c.is_control() => format!("\\u{:04x}", c as u32).chars().collect(), c => vec![c] }).collect::<String>()) }
fn main() {
    let mut args = env::args().skip(1);
    let command = args.next();
    if command.as_deref() != Some("scan") { eprintln!("Usage: web2rust scan <project-directory>"); std::process::exit(2); }
    let Some(root) = args.next() else { eprintln!("missing project directory"); std::process::exit(2); };
    if args.next().is_some() { eprintln!("unexpected extra argument"); std::process::exit(2); }
    match scan(Path::new(&root), &ScanOptions::default()) {
        Ok(r) => {
            let files = r.files.iter().map(|f| format!("{{\"path\":{},\"kind\":{},\"bytes\":{}}}", quote(&f.path), quote(match f.kind { FileKind::Html => "html", FileKind::Css => "css", FileKind::JavaScript => "javascript", FileKind::TypeScript => "typescript", FileKind::Json => "json", FileKind::Other => "other" }), f.bytes)).collect::<Vec<_>>().join(",");
            let deps = r.dependencies.iter().map(|d| quote(&d.name)).collect::<Vec<_>>().join(",");
            let warnings = r.warnings.iter().map(|w| quote(w)).collect::<Vec<_>>().join(",");
            let s = r.signals;
            println!("{{\"root\":{},\"files\":[{}],\"dependencies\":[{}],\"signals\":{{\"electron\":{},\"react\":{},\"vue\":{},\"html\":{},\"css\":{},\"javascript\":{},\"typescript\":{}}},\"warnings\":[{}],\"truncated\":{}}}", quote(&r.root), files, deps, s.electron, s.react, s.vue, s.html, s.css, s.javascript, s.typescript, warnings, r.truncated);
        }
        Err(e) => { eprintln!("web2rust: {e}"); std::process::exit(1); }
    }
}
