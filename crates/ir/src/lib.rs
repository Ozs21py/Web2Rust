//! Shared semantic model between framework parsers and native backends.
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Application {
    pub metadata: ApplicationMetadata,
    pub components: Vec<Component>,
    pub state_graph: StateGraph,
    pub event_graph: EventGraph,
    pub dependencies: DependencyGraph,
    pub file_accounting: Vec<FileAccounting>,
    pub diagnostics: Vec<Diagnostic>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApplicationMetadata {
    pub name: String,
    pub source_entry: String,
    pub source_framework: String,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Component {
    pub kind: ComponentKind,
    pub tag: String,
    pub text: String,
    pub id: Option<String>,
    pub classes: Vec<String>,
    pub styles: Vec<StyleDeclaration>,
    pub children: Vec<Component>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ComponentKind {
    Container,
    Text,
    Button,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StyleDeclaration {
    pub property: String,
    pub value: String,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct StateGraph {
    pub nodes: Vec<StateNode>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StateNode {
    pub id: String,
    pub initial_value: String,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EventGraph {
    pub events: Vec<EventNode>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EventNode {
    pub component_id: String,
    pub event: String,
    pub source: String,
    pub supported: bool,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DependencyGraph {
    pub dependencies: Vec<String>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Diagnostic {
    pub severity: Severity,
    pub code: String,
    pub message: String,
    pub source: Option<String>,
}
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Severity {
    Info,
    Warning,
    Error,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileAccounting {
    pub path: String,
    pub kind: String,
    pub disposition: FileDisposition,
    pub reason: String,
}
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FileDisposition {
    Translated,
    PartiallyTranslated,
    Copied,
    Unsupported,
    Pending,
}
