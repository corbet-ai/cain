//! Declared execution node model and validation.

use std::collections::BTreeMap;
use std::fmt;

use serde::{Deserialize, Serialize};

/// Data confidentiality zone, matching the `cai` order vocabulary.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Zone {
    Public,
    Private,
    Confidential,
}

impl Zone {
    pub fn as_str(self) -> &'static str {
        match self {
            Zone::Public => "public",
            Zone::Private => "private",
            Zone::Confidential => "confidential",
        }
    }
}

impl fmt::Display for Zone {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Declared node health state (data only; `cain` never probes machines).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Health {
    #[default]
    Declared,
    Up,
    Down,
    Draining,
}

impl Health {
    pub fn as_str(self) -> &'static str {
        match self {
            Health::Declared => "declared",
            Health::Up => "up",
            Health::Down => "down",
            Health::Draining => "draining",
        }
    }
}

impl fmt::Display for Health {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Declared execution node where a run may land.
///
/// JSON serialization emits strictly these five fields in declaration order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Node {
    pub id: String,
    pub kind: String,
    pub zone: Zone,
    pub capacity: u64,
    #[serde(default)]
    pub health: Health,
}

/// Closed set of structured error categories emitted by registry loading and validation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ErrorKind {
    IoError,
    InvalidToml,
    UnknownField,
    MissingField,
    InvalidType,
    InvalidId,
    InvalidKind,
    InvalidZone,
    InvalidCapacity,
    InvalidHealth,
    DuplicateId,
}

impl ErrorKind {
    pub fn as_str(self) -> &'static str {
        match self {
            ErrorKind::IoError => "io_error",
            ErrorKind::InvalidToml => "invalid_toml",
            ErrorKind::UnknownField => "unknown_field",
            ErrorKind::MissingField => "missing_field",
            ErrorKind::InvalidType => "invalid_type",
            ErrorKind::InvalidId => "invalid_id",
            ErrorKind::InvalidKind => "invalid_kind",
            ErrorKind::InvalidZone => "invalid_zone",
            ErrorKind::InvalidCapacity => "invalid_capacity",
            ErrorKind::InvalidHealth => "invalid_health",
            ErrorKind::DuplicateId => "duplicate_id",
        }
    }
}

impl fmt::Display for ErrorKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Structured error record for a single registry violation.
///
/// Never echoes arbitrary file values or free text beyond the offending file and field name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NodeError {
    pub kind: ErrorKind,
    pub file: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub other_file: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub field: Option<String>,
    pub reason: String,
}

impl NodeError {
    pub fn new(
        kind: ErrorKind,
        file: impl Into<String>,
        field: Option<String>,
        reason: impl Into<String>,
    ) -> Self {
        Self {
            kind,
            file: file.into(),
            other_file: None,
            field,
            reason: reason.into(),
        }
    }

    pub fn duplicate_id(file: impl Into<String>, other_file: impl Into<String>) -> Self {
        let file = file.into();
        let other_file = other_file.into();
        let reason = format!("duplicate node id in {other_file} and {file}");
        Self {
            kind: ErrorKind::DuplicateId,
            file,
            other_file: Some(other_file),
            field: Some("id".to_owned()),
            reason,
        }
    }
}

impl fmt::Display for NodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.field {
            Some(field) => write!(
                f,
                "{}: field `{field}` ({}): {}",
                self.file, self.kind, self.reason
            ),
            None => write!(f, "{}: ({}): {}", self.file, self.kind, self.reason),
        }
    }
}

/// Error returned when loading or validating a node registry fails.
///
/// Wraps the non-empty list of collected [`NodeError`] records (first error is primary).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoadError {
    errors: Vec<NodeError>,
}

impl LoadError {
    pub fn single(err: NodeError) -> Self {
        Self { errors: vec![err] }
    }

    pub fn from_errors(errors: Vec<NodeError>) -> Self {
        assert!(
            !errors.is_empty(),
            "LoadError::from_errors requires at least one error"
        );
        Self { errors }
    }

    pub fn primary(&self) -> &NodeError {
        &self.errors[0]
    }

    pub fn kind(&self) -> ErrorKind {
        self.primary().kind
    }

    pub fn file(&self) -> &str {
        &self.primary().file
    }

    pub fn other_file(&self) -> Option<&str> {
        self.primary().other_file.as_deref()
    }

    pub fn field(&self) -> Option<&str> {
        self.primary().field.as_deref()
    }

    pub fn reason(&self) -> &str {
        &self.primary().reason
    }

    pub fn errors(&self) -> &[NodeError] {
        &self.errors
    }
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.primary().fmt(f)
    }
}

impl std::error::Error for LoadError {}

/// A parsed node paired with its source filename for deterministic error reporting.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NodeEntry {
    pub file: String,
    pub node: Node,
}

/// Loaded node set together with any load or validation errors.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NodeSet {
    entries: Vec<NodeEntry>,
    nodes: Vec<Node>,
    load_errors: Vec<NodeError>,
    errors: Vec<NodeError>,
}

impl NodeSet {
    /// Construct a `NodeSet` from parsed entries and any load-phase errors.
    pub fn from_parts(mut entries: Vec<NodeEntry>, load_errors: Vec<NodeError>) -> Self {
        entries.sort_by(|a, b| a.file.cmp(&b.file));
        let mut nodes: Vec<Node> = entries.iter().map(|e| e.node.clone()).collect();
        nodes.sort_by(|a, b| a.id.cmp(&b.id));
        let errors = load_errors.clone();
        Self {
            entries,
            nodes,
            load_errors,
            errors,
        }
    }

    /// Construct a `NodeSet` directly from in-memory nodes (primarily for tests).
    pub fn from_nodes(nodes: Vec<Node>) -> Self {
        let entries = nodes
            .into_iter()
            .enumerate()
            .map(|(i, node)| NodeEntry {
                file: format!("<node#{i}>"),
                node,
            })
            .collect();
        Self::from_parts(entries, Vec::new())
    }

    /// Validate all loaded entries: id/kind shapes, `capacity > 0`, and id uniqueness.
    pub fn validate(&mut self) -> Result<(), LoadError> {
        let mut all_errors = self.load_errors.clone();
        let mut seen_ids: BTreeMap<&str, &str> = BTreeMap::new();

        for entry in &self.entries {
            if !is_valid_ident(&entry.node.id) {
                all_errors.push(NodeError::new(
                    ErrorKind::InvalidId,
                    &entry.file,
                    Some("id".to_owned()),
                    "invalid id: must match [a-z0-9][a-z0-9-]*",
                ));
            }
            if !is_valid_ident(&entry.node.kind) {
                all_errors.push(NodeError::new(
                    ErrorKind::InvalidKind,
                    &entry.file,
                    Some("kind".to_owned()),
                    "invalid kind: must match [a-z0-9][a-z0-9-]*",
                ));
            }
            if entry.node.capacity == 0 {
                all_errors.push(NodeError::new(
                    ErrorKind::InvalidCapacity,
                    &entry.file,
                    Some("capacity".to_owned()),
                    "capacity must be greater than 0",
                ));
            }
            if !entry.node.id.is_empty() {
                if let Some(first_file) = seen_ids.get(entry.node.id.as_str()) {
                    all_errors.push(NodeError::duplicate_id(&entry.file, *first_file));
                } else {
                    seen_ids.insert(entry.node.id.as_str(), entry.file.as_str());
                }
            }
        }

        all_errors.sort_by(|a, b| a.file.cmp(&b.file));
        self.errors = all_errors;
        if self.errors.is_empty() {
            Ok(())
        } else {
            Err(LoadError::from_errors(self.errors.clone()))
        }
    }

    /// All nodes in the set, sorted by `id`.
    pub fn nodes(&self) -> &[Node] {
        &self.nodes
    }

    /// Look up a single node by `id`.
    pub fn get(&self, id: &str) -> Option<&Node> {
        self.nodes.iter().find(|n| n.id == id)
    }

    /// All collected load and validation errors.
    pub fn errors(&self) -> &[NodeError] {
        &self.errors
    }
}

/// Validate lowercase identifier shape `[a-z0-9][a-z0-9-]*`.
pub fn is_valid_ident(s: &str) -> bool {
    !s.is_empty()
        && s.bytes()
            .enumerate()
            .all(|(i, b)| b.is_ascii_lowercase() || b.is_ascii_digit() || (i > 0 && b == b'-'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valid_ident_shapes() {
        assert!(is_valid_ident("node-alpha"));
        assert!(is_valid_ident("n1"));
        assert!(is_valid_ident("image-to-3d"));
        assert!(!is_valid_ident(""));
        assert!(!is_valid_ident("-leading-dash"));
        assert!(!is_valid_ident("Upper"));
        assert!(!is_valid_ident("under_score"));
        assert!(!is_valid_ident("has space"));
    }

    #[test]
    fn validate_rejects_zero_capacity_and_duplicate_id() {
        let mut set = NodeSet::from_parts(
            vec![
                NodeEntry {
                    file: "a.toml".into(),
                    node: Node {
                        id: "node-alpha".into(),
                        kind: "act".into(),
                        zone: Zone::Private,
                        capacity: 1,
                        health: Health::Declared,
                    },
                },
                NodeEntry {
                    file: "b.toml".into(),
                    node: Node {
                        id: "node-alpha".into(),
                        kind: "act".into(),
                        zone: Zone::Public,
                        capacity: 0,
                        health: Health::Up,
                    },
                },
            ],
            Vec::new(),
        );
        let err = set.validate().expect_err("must reject invalid set");
        assert_eq!(err.errors().len(), 2);
        assert_eq!(err.errors()[0].kind, ErrorKind::InvalidCapacity);
        assert_eq!(err.errors()[0].file, "b.toml");
        assert_eq!(err.errors()[0].field.as_deref(), Some("capacity"));
        assert_eq!(err.errors()[1].kind, ErrorKind::DuplicateId);
        assert_eq!(err.errors()[1].file, "b.toml");
        assert_eq!(err.errors()[1].other_file.as_deref(), Some("a.toml"));
    }
}
