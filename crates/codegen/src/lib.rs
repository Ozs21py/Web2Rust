//! Generates a standalone Rust + native WinUI 3 application from the supported IR subset.
use ir::{Application, Component, ComponentKind, Diagnostic, Severity, StyleDeclaration};
use proc_macro2::TokenStream;
use quote::quote;
use std::path::Path;

#[derive(Debug)]
pub struct GeneratedFile {
    pub path: String,
    pub content: String,
}
#[derive(Debug)]
pub struct Generation {
    pub files: Vec<GeneratedFile>,
    pub diagnostics: Vec<Diagnostic>,
}

pub fn generate(app: &Application) -> Result<Generation, String> {
    let mut diagnostics = app.diagnostics.clone();
    for component in &app.components {
        inspect_styles(component, &mut diagnostics);
    }
    let component_exprs = app
        .components
        .iter()
        .map(component_tokens)
        .collect::<Vec<_>>();
    if component_exprs.len() > 32 {
        return Err("the native layout currently supports at most 32 top-level components".into());
    }
    let app_title = proc_macro2::Literal::string(&app.metadata.name);
    let source = quote! {
        use windows_reactor::*;
        struct GeneratedApp;
        impl Component for GeneratedApp {
            type Input = ();
            type Message = ();
            fn create(_: &(), _: &ComponentContext<Self>) -> Self { Self }
            fn update(&mut self, _: (), _: &ComponentContext<Self>) {}
            fn view(&self, _: &(), context: &mut ViewContext<Self>) -> View {
                let content = StackPanel::new().spacing(8.0).children((#(#component_exprs,)*));
                context.window_frame(#app_title, content)
            }
        }
        fn main() { App::run_component::<GeneratedApp>(()).expect("WinUI application failed to start"); }
    }.to_string();
    let package = package_name(&app.metadata.name);
    let cargo_toml = format!("[package]\nname = \"{package}\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[dependencies]\nwindows-reactor = \"=0.101.0\"\n");
    let report = serde_json::to_string_pretty(&serde_json::json!({"ir": app, "diagnostics": diagnostics, "native_runtime": "WinUI 3 via windows-reactor 0.101.0", "chromium_embedded": false, "javascript_runtime_embedded": false})).map_err(|e| e.to_string())?;
    Ok(Generation {
        files: vec![
            GeneratedFile {
                path: "Cargo.toml".into(),
                content: cargo_toml,
            },
            GeneratedFile {
                path: "src/main.rs".into(),
                content: source,
            },
            GeneratedFile {
                path: "conversion-report.json".into(),
                content: report,
            },
        ],
        diagnostics,
    })
}

fn package_name(name: &str) -> String {
    let mut out = String::new();
    for c in name.to_ascii_lowercase().chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c);
        } else if !out.ends_with('-') {
            out.push('-');
        }
    }
    let out = out.trim_matches('-');
    if out.is_empty() {
        "web2rust-app".into()
    } else {
        format!("web2rust-{out}")
    }
}

fn component_tokens(component: &Component) -> TokenStream {
    let text = proc_macro2::Literal::string(&component.text);
    let expr = match component.kind {
        ComponentKind::Container => {
            let children = component
                .children
                .iter()
                .map(component_tokens)
                .collect::<Vec<_>>();
            quote!(StackPanel::new().spacing(8.0).children((#(#children,)*)))
        }
        ComponentKind::Text => {
            let font_size = component
                .styles
                .iter()
                .rev()
                .find_map(|s| pixel_value(s, "font-size"));
            if let Some(size) = font_size {
                quote!(TextBlock::new().text(#text).font_size(#size))
            } else {
                quote!(TextBlock::new().text(#text))
            }
        }
        ComponentKind::Button => quote!(Button::new().content(#text)),
    };
    expr
}
fn pixel_value(style: &StyleDeclaration, property: &str) -> Option<f64> {
    if style.property != property {
        return None;
    }
    let value = style.value.trim().strip_suffix("px")?.trim();
    value.parse().ok()
}
fn inspect_styles(component: &Component, diagnostics: &mut Vec<Diagnostic>) {
    for style in &component.styles {
        if component.kind == ComponentKind::Text && pixel_value(style, "font-size").is_some() {
            continue;
        }
        diagnostics.push(Diagnostic { severity: Severity::Warning, code: "CSS_PROPERTY_UNSUPPORTED".into(), message: format!("CSS property '{}' value '{}' is recorded but not applied in this generated control", style.property, style.value), source: component.id.clone() });
    }
    for child in &component.children {
        inspect_styles(child, diagnostics);
    }
}

/// Writes generated text files under a destination, rejecting path escapes.
pub fn write_project(generation: &Generation, destination: &Path) -> Result<(), String> {
    for file in &generation.files {
        let relative = Path::new(&file.path);
        if relative.is_absolute()
            || relative
                .components()
                .any(|c| matches!(c, std::path::Component::ParentDir))
        {
            return Err(format!("unsafe generated path: {}", file.path));
        }
        let path = destination.join(relative);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
        }
        std::fs::write(&path, &file.content).map_err(|e| format!("{}: {e}", path.display()))?;
    }
    Ok(())
}
