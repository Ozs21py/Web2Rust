//! HTML5 parsing adapter. Only an explicit native-safe HTML subset enters the IR.
use cssparser::{Parser, Token};
use ir::{
    Application, ApplicationMetadata, Component, ComponentKind, Diagnostic, EventGraph, EventNode,
    Severity, StateGraph, StyleDeclaration,
};
use scraper::{ElementRef, Html, Selector};

#[derive(Debug)]
pub struct ParseError(pub String);
impl std::fmt::Display for ParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}
impl std::error::Error for ParseError {}

pub fn stylesheet_links(html: &str) -> Vec<String> {
    let document = Html::parse_document(html);
    let selector = Selector::parse("link[rel=stylesheet]").expect("constant selector");
    document
        .select(&selector)
        .filter_map(|link| link.value().attr("href").map(str::to_owned))
        .collect()
}

pub fn parse_html(
    name: &str,
    entry: &str,
    html: &str,
    stylesheets: &[(String, String)],
) -> Result<Application, ParseError> {
    let document = Html::parse_document(html);
    let body_selector = Selector::parse("body")
        .map_err(|e| ParseError(format!("internal body selector error: {e}")))?;
    let body = document
        .select(&body_selector)
        .next()
        .ok_or_else(|| ParseError("HTML parser produced no body element".into()))?;
    let mut diagnostics = Vec::new();
    let mut rules = Vec::new();
    for (source, css) in stylesheets {
        parse_stylesheet(css, source, &mut rules, &mut diagnostics);
    }
    let style_selector = Selector::parse("style").expect("constant selector");
    for style in document.select(&style_selector) {
        let css = style.text().collect::<String>();
        parse_stylesheet(&css, entry, &mut rules, &mut diagnostics);
    }
    let mut events = Vec::new();
    let mut next_id = 0usize;
    let components = body
        .children()
        .filter_map(|n| {
            if let Some(el) = ElementRef::wrap(n) {
                convert_element(el, &rules, &mut events, &mut diagnostics, &mut next_id)
            } else {
                n.value()
                    .as_text()
                    .map(|t| t.to_string())
                    .and_then(|t| component_text(&t))
            }
        })
        .collect();
    let script_selector = Selector::parse("script")
        .map_err(|e| ParseError(format!("internal script selector error: {e}")))?;
    for script in document.select(&script_selector) {
        let source = script.text().collect::<String>();
        if !source.trim().is_empty() || script.value().attr("src").is_some() {
            diagnostics.push(Diagnostic { severity: Severity::Warning, code: "JS_UNSUPPORTED".into(), message: "JavaScript source is inventoried but not semantically parsed or translated in this milestone; it is never executed".into(), source: Some(entry.into()) });
        }
    }
    for href in stylesheet_links(html) {
        let normalized = href
            .trim_start_matches("./")
            .split(['?', '#'])
            .next()
            .unwrap_or(&href);
        if !stylesheets
            .iter()
            .any(|(path, _)| path.ends_with(normalized))
        {
            diagnostics.push(Diagnostic {
                severity: Severity::Warning,
                code: "CSS_EXTERNAL_REFERENCE".into(),
                message: format!(
                    "stylesheet reference '{href}' was not resolved to a local project file"
                ),
                source: Some(entry.into()),
            });
        }
    }
    Ok(Application {
        metadata: ApplicationMetadata {
            name: name.into(),
            source_entry: entry.into(),
            source_framework: "html5".into(),
        },
        components,
        state_graph: StateGraph::default(),
        event_graph: EventGraph { events },
        dependencies: Default::default(),
        file_accounting: Vec::new(),
        diagnostics,
    })
}

fn convert_element(
    el: ElementRef<'_>,
    rules: &[CssRule],
    events: &mut Vec<EventNode>,
    diagnostics: &mut Vec<Diagnostic>,
    next_id: &mut usize,
) -> Option<Component> {
    let tag = el.value().name().to_ascii_lowercase();
    if matches!(
        tag.as_str(),
        "script" | "style" | "meta" | "link" | "title" | "head"
    ) {
        return None;
    }
    let kind = match tag.as_str() {
        "html" | "body" | "main" | "section" | "article" | "div" | "header" | "footer" | "nav" => {
            ComponentKind::Container
        }
        "h1" | "h2" | "h3" | "p" | "span" | "label" => ComponentKind::Text,
        "button" => ComponentKind::Button,
        "br" => {
            return Some(Component {
                kind: ComponentKind::Text,
                tag,
                text: "\n".into(),
                id: None,
                classes: vec![],
                styles: vec![],
                children: vec![],
            });
        }
        _ => {
            diagnostics.push(Diagnostic {
                severity: Severity::Warning,
                code: "HTML_UNSUPPORTED_ELEMENT".into(),
                message: format!(
                    "element <{tag}> is outside the native HTML subset and was omitted"
                ),
                source: None,
            });
            return None;
        }
    };
    let id = el.value().attr("id").map(str::to_owned);
    let classes = el.value().classes().map(str::to_owned).collect::<Vec<_>>();
    let component_id = id.clone().unwrap_or_else(|| {
        let x = format!("component-{}", *next_id);
        *next_id += 1;
        x
    });
    for (attr, value) in el.value().attrs() {
        let event_name = attr;
        if event_name.starts_with("on") {
            let event = event_name.trim_start_matches("on").to_owned();
            events.push(EventNode {
                component_id: component_id.clone(),
                event,
                source: value.to_string(),
                supported: false,
            });
            diagnostics.push(Diagnostic { severity: Severity::Warning, code: "JS_INLINE_EVENT_UNSUPPORTED".into(), message: format!("inline handler '{event_name}' was recorded but not translated; it will not run in the generated app"), source: id.clone() });
        }
    }
    let mut styles = Vec::new();
    for rule in rules {
        if rule.selector.matches(&el) {
            styles.extend(rule.styles.iter().cloned());
        }
    }
    if let Some(inline) = el.value().attr("style") {
        match parse_declarations(inline) {
            Ok(decls) => styles.extend(decls),
            Err(message) => diagnostics.push(Diagnostic {
                severity: Severity::Warning,
                code: "CSS_INLINE_PARSE_ERROR".into(),
                message,
                source: Some(component_id.clone()),
            }),
        }
    }
    let mut children = Vec::new();
    let mut own_text = String::new();
    for child in el.children() {
        if let Some(child_el) = ElementRef::wrap(child) {
            if let Some(c) = convert_element(child_el, rules, events, diagnostics, next_id) {
                children.push(c);
            }
        } else if let Some(t) = child.value().as_text() {
            let t = t.trim();
            if !t.is_empty() {
                own_text.push_str(t);
            }
        }
    }
    if matches!(kind, ComponentKind::Text | ComponentKind::Button) {
        own_text = el.text().collect::<String>().trim().to_owned();
    }
    if !own_text.is_empty() && kind != ComponentKind::Text {
        if let Some(t) = component_text(&own_text) {
            children.insert(0, t);
        }
    }
    Some(Component {
        kind,
        tag,
        text: own_text,
        id,
        classes,
        styles,
        children,
    })
}
fn component_text(value: &str) -> Option<Component> {
    let value = value.trim();
    if value.is_empty() {
        return None;
    }
    Some(Component {
        kind: ComponentKind::Text,
        tag: "#text".into(),
        text: value.into(),
        id: None,
        classes: vec![],
        styles: vec![],
        children: vec![],
    })
}

struct CssRule {
    selector: Selector,
    styles: Vec<StyleDeclaration>,
}
fn parse_stylesheet(
    css: &str,
    source: &str,
    rules: &mut Vec<CssRule>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let mut rest = css;
    while let Some(open) = rest.find('{') {
        let selector_text = rest[..open].trim();
        let after = &rest[open + 1..];
        let Some(close) = after.find('}') else {
            diagnostics.push(Diagnostic {
                severity: Severity::Warning,
                code: "CSS_UNCLOSED_RULE".into(),
                message: "stylesheet ended inside a rule".into(),
                source: Some(source.into()),
            });
            break;
        };
        let block = &after[..close];
        if selector_text.starts_with('@') {
            diagnostics.push(Diagnostic {
                severity: Severity::Warning,
                code: "CSS_AT_RULE_UNSUPPORTED".into(),
                message: format!("at-rule '{selector_text}' is not supported"),
                source: Some(source.into()),
            });
        } else if let Ok(selector) = Selector::parse(selector_text) {
            match parse_declarations(block) {
                Ok(styles) => rules.push(CssRule { selector, styles }),
                Err(message) => diagnostics.push(Diagnostic {
                    severity: Severity::Warning,
                    code: "CSS_DECLARATION_PARSE_ERROR".into(),
                    message,
                    source: Some(source.into()),
                }),
            }
        } else {
            diagnostics.push(Diagnostic {
                severity: Severity::Warning,
                code: "CSS_SELECTOR_UNSUPPORTED".into(),
                message: format!(
                    "selector '{selector_text}' is outside the supported selector subset"
                ),
                source: Some(source.into()),
            });
        }
        rest = &after[close + 1..];
    }
}
fn parse_declarations(input: &str) -> Result<Vec<StyleDeclaration>, String> {
    let mut parser = Parser::new(input);
    let mut out = Vec::new();
    while !parser.is_exhausted() {
        let name = match parser.expect_ident() {
            Ok(v) => v.to_ascii_lowercase(),
            Err(_) => {
                let _ = parser.next();
                continue;
            }
        };
        if parser.expect_colon().is_err() {
            continue;
        }
        let start = parser.position();
        let mut ended_by_semicolon = false;
        while !parser.is_exhausted() {
            match parser.next() {
                Ok(Token::Semicolon) => {
                    ended_by_semicolon = true;
                    break;
                }
                Ok(_) => {}
                Err(_) => break,
            }
        }
        let value = parser
            .slice_from(start)
            .trim()
            .trim_end_matches(';')
            .trim()
            .to_owned();
        if !value.is_empty() {
            out.push(StyleDeclaration {
                property: name,
                value,
            });
        }
        if !ended_by_semicolon {
            break;
        }
    }
    Ok(out)
}
