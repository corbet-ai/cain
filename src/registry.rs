//! Strict loader for declared execution node files (`<dir>/*.toml`).

use std::fs;
use std::path::Path;

use serde::Deserialize;

use crate::model::{
    ErrorKind, Health, LoadError, Node, NodeEntry, NodeError, NodeSet, Zone, is_valid_ident,
};

const KNOWN_FIELDS: &[&str] = &["id", "kind", "zone", "capacity", "health", "notes"];
const REQUIRED_FIELDS: &[&str] = &["id", "kind", "zone", "capacity"];

/// Raw TOML representation; accepts and discards `notes` while denying all unknown fields.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawNode {
    id: String,
    kind: String,
    zone: Zone,
    capacity: u64,
    #[serde(default)]
    health: Health,
    #[serde(default)]
    #[allow(dead_code)]
    notes: Option<String>,
}

impl RawNode {
    fn into_node(self) -> Node {
        Node {
            id: self.id,
            kind: self.kind,
            zone: self.zone,
            capacity: self.capacity,
            health: self.health,
        }
    }
}

/// Load and validate all `*.toml` node declarations from `dir` in sorted filename order.
pub fn load(dir: &Path) -> Result<NodeSet, LoadError> {
    let read_dir = fs::read_dir(dir).map_err(|_| {
        let dir_label = dir
            .file_name()
            .and_then(|n| n.to_str())
            .filter(|s| !s.is_empty())
            .unwrap_or("nodes")
            .to_owned();
        LoadError::single(NodeError::new(
            ErrorKind::IoError,
            dir_label,
            None,
            "cannot read nodes directory",
        ))
    })?;

    let mut paths = Vec::new();
    for entry in read_dir {
        let Ok(entry) = entry else {
            return Err(LoadError::single(NodeError::new(
                ErrorKind::IoError,
                "nodes",
                None,
                "cannot read directory entry",
            )));
        };
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) == Some("toml")
            && !fs::metadata(&path).is_ok_and(|m| m.is_dir())
        {
            paths.push(path);
        }
    }
    paths.sort_by(|a, b| a.file_name().cmp(&b.file_name()));

    let mut entries = Vec::new();
    let mut load_errors = Vec::new();

    for path in paths {
        let file = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("unknown.toml")
            .to_owned();
        match fs::metadata(&path) {
            Ok(meta) if !meta.is_file() => {
                load_errors.push(NodeError::new(
                    ErrorKind::IoError,
                    file,
                    None,
                    "node file is not a regular file",
                ));
                continue;
            }
            Err(_) => {
                load_errors.push(NodeError::new(
                    ErrorKind::IoError,
                    file,
                    None,
                    "cannot read node file",
                ));
                continue;
            }
            Ok(_) => {}
        }
        match fs::read_to_string(&path) {
            Ok(text) => match parse_node_toml(&file, &text) {
                Ok(node) => entries.push(NodeEntry { file, node }),
                Err(errs) => load_errors.extend(errs),
            },
            Err(_) => {
                load_errors.push(NodeError::new(
                    ErrorKind::IoError,
                    file,
                    None,
                    "cannot read node file",
                ));
            }
        }
    }

    let mut set = NodeSet::from_parts(entries, load_errors);
    set.validate()?;
    Ok(set)
}

/// Parse and validate a single node declaration from a TOML string (primarily for tests).
pub fn load_str(text: &str) -> Result<Node, LoadError> {
    load_named_str("<inline>", text)
}

/// Parse and validate a single node declaration from a TOML string with a caller-supplied filename.
pub fn load_named_str(file: &str, text: &str) -> Result<Node, LoadError> {
    let mut set = match parse_node_toml(file, text) {
        Ok(node) => NodeSet::from_parts(
            vec![NodeEntry {
                file: file.to_owned(),
                node,
            }],
            Vec::new(),
        ),
        Err(errs) => NodeSet::from_parts(Vec::new(), errs),
    };
    set.validate()?;
    Ok(set.nodes()[0].clone())
}

fn parse_node_toml(file: &str, text: &str) -> Result<Node, Vec<NodeError>> {
    match toml::from_str::<RawNode>(text) {
        Ok(raw) => Ok(raw.into_node()),
        Err(_) => Err(diagnose_toml_error(file, text)),
    }
}

/// Inspect a failed TOML document via `toml::Table` without echoing raw values from the file.
fn diagnose_toml_error(file: &str, text: &str) -> Vec<NodeError> {
    let Ok(table) = toml::from_str::<toml::Table>(text) else {
        return vec![NodeError::new(
            ErrorKind::InvalidToml,
            file,
            None,
            "invalid TOML syntax",
        )];
    };

    let mut errors = Vec::new();

    let mut unknown_keys: Vec<&String> = table
        .keys()
        .filter(|k| !KNOWN_FIELDS.contains(&k.as_str()))
        .collect();
    unknown_keys.sort();
    for key in unknown_keys {
        errors.push(NodeError::new(
            ErrorKind::UnknownField,
            file,
            Some(key.clone()),
            format!("unknown field `{key}`"),
        ));
    }

    for &req in REQUIRED_FIELDS {
        if !table.contains_key(req) {
            errors.push(NodeError::new(
                ErrorKind::MissingField,
                file,
                Some(req.to_owned()),
                format!("missing required field `{req}`"),
            ));
        }
    }

    check_ident_field(&table, file, "id", ErrorKind::InvalidId, &mut errors);
    check_ident_field(&table, file, "kind", ErrorKind::InvalidKind, &mut errors);

    if let Some(val) = table.get("zone") {
        match val.as_str() {
            Some(s) if s.parse::<Zone>().is_ok() => {}
            Some(_) => errors.push(NodeError::new(
                ErrorKind::InvalidZone,
                file,
                Some("zone".to_owned()),
                "invalid zone: expected public, private, or confidential",
            )),
            None => errors.push(NodeError::new(
                ErrorKind::InvalidType,
                file,
                Some("zone".to_owned()),
                "expected string",
            )),
        }
    }

    if let Some(val) = table.get("capacity") {
        match val.as_integer() {
            Some(n) if n > 0 => {}
            Some(_) => errors.push(NodeError::new(
                ErrorKind::InvalidCapacity,
                file,
                Some("capacity".to_owned()),
                "capacity must be greater than 0",
            )),
            None => errors.push(NodeError::new(
                ErrorKind::InvalidType,
                file,
                Some("capacity".to_owned()),
                "expected positive integer",
            )),
        }
    }

    if let Some(val) = table.get("health") {
        match val.as_str() {
            Some("declared" | "up" | "down" | "draining") => {}
            Some(_) => errors.push(NodeError::new(
                ErrorKind::InvalidHealth,
                file,
                Some("health".to_owned()),
                "invalid health: expected declared, up, down, or draining",
            )),
            None => errors.push(NodeError::new(
                ErrorKind::InvalidType,
                file,
                Some("health".to_owned()),
                "expected string",
            )),
        }
    }

    if let Some(val) = table.get("notes")
        && val.as_str().is_none()
    {
        errors.push(NodeError::new(
            ErrorKind::InvalidType,
            file,
            Some("notes".to_owned()),
            "expected string",
        ));
    }

    if errors.is_empty() {
        errors.push(NodeError::new(
            ErrorKind::InvalidToml,
            file,
            None,
            "invalid node declaration",
        ));
    }

    errors
}

fn check_ident_field(
    table: &toml::Table,
    file: &str,
    field: &str,
    invalid_kind: ErrorKind,
    errors: &mut Vec<NodeError>,
) {
    if let Some(val) = table.get(field) {
        match val.as_str() {
            Some(s) if is_valid_ident(s) => {}
            Some(_) => errors.push(NodeError::new(
                invalid_kind,
                file,
                Some(field.to_owned()),
                format!("invalid {field}: must match [a-z0-9][a-z0-9-]*"),
            )),
            None => errors.push(NodeError::new(
                ErrorKind::InvalidType,
                file,
                Some(field.to_owned()),
                "expected string",
            )),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn load_str_accepts_valid_and_ignores_notes() {
        let node = load_str(
            r#"
id = "node-alpha"
kind = "act"
zone = "private"
capacity = 2
notes = "must not appear in JSON"
"#,
        )
        .expect("valid node");
        assert_eq!(node.id, "node-alpha");
        assert_eq!(node.health, Health::Declared);
        let json = serde_json::to_string(&node).expect("serialize");
        assert!(!json.contains("notes"));
        assert!(!json.contains("must not appear"));
    }

    #[test]
    fn load_str_rejects_unknown_field_without_echoing_value() {
        let err = load_str(
            r#"
id = "node-alpha"
kind = "act"
zone = "private"
capacity = 2
secret_host = "do-not-leak-me"
"#,
        )
        .expect_err("must reject unknown field");
        assert_eq!(err.kind(), ErrorKind::UnknownField);
        assert_eq!(err.field(), Some("secret_host"));
        assert!(!err.reason().contains("do-not-leak-me"));
    }

    #[test]
    fn load_str_rejects_bad_zone_without_echoing_value() {
        let err = load_str(
            r#"
id = "node-alpha"
kind = "act"
zone = "secret-zone-name"
capacity = 2
"#,
        )
        .expect_err("must reject bad zone");
        assert_eq!(err.kind(), ErrorKind::InvalidZone);
        assert_eq!(err.field(), Some("zone"));
        assert!(!err.reason().contains("secret-zone-name"));
    }

    #[test]
    fn load_str_rejects_missing_required_field() {
        let err = load_str(
            r#"
id = "node-alpha"
kind = "act"
zone = "private"
"#,
        )
        .expect_err("must reject missing capacity");
        assert_eq!(err.kind(), ErrorKind::MissingField);
        assert_eq!(err.field(), Some("capacity"));
    }
}
