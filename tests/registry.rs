use std::fs;
use std::path::Path;
use std::process::{Command, Output};

use serde_json::Value;
use tempfile::TempDir;

fn cain(nodes_dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_cain"))
        .arg("--nodes")
        .arg(nodes_dir)
        .args(args)
        .output()
        .expect("run cain binary")
}

fn write_node_file(dir: &Path, filename: &str, body: &str) {
    fs::write(dir.join(filename), body).expect("write node fixture");
}

#[test]
fn shipped_example_passes_check_human_and_json() {
    let nodes_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("nodes");

    let human = cain(&nodes_dir, &["nodes", "check"]);
    assert!(human.status.success());
    assert_eq!(
        String::from_utf8(human.stdout).unwrap().trim(),
        "ok: 1 nodes"
    );

    let json_out = cain(&nodes_dir, &["nodes", "check", "--json"]);
    assert!(json_out.status.success());
    let v: Value = serde_json::from_slice(&json_out.stdout).expect("parse check json");
    assert_eq!(v["ok"], Value::Bool(true));
    assert_eq!(v["count"], Value::from(1));
}

#[test]
fn valid_set_loads_and_lists_sorted_with_filters_and_json_shape() {
    let dir = TempDir::new().unwrap();
    write_node_file(
        dir.path(),
        "a-first.toml",
        r#"
id = "node-beta"
kind = "code-review"
zone = "public"
capacity = 2
health = "up"
notes = "internal operator note that must not appear in json"
"#,
    );
    write_node_file(
        dir.path(),
        "z-second.toml",
        r#"
id = "node-alpha"
kind = "act"
zone = "private"
capacity = 8
"#,
    );

    let human = cain(dir.path(), &["nodes", "list"]);
    assert!(human.status.success());
    let stdout = String::from_utf8(human.stdout).unwrap();
    let lines: Vec<&str> = stdout.lines().collect();
    assert_eq!(
        lines,
        vec![
            "node-alpha act private 8 declared",
            "node-beta code-review public 2 up",
        ]
    );

    let json_out = cain(dir.path(), &["nodes", "list", "--json"]);
    assert!(json_out.status.success());
    let arr: Vec<Value> = serde_json::from_slice(&json_out.stdout).expect("parse list json");
    assert_eq!(arr.len(), 2);

    assert_eq!(arr[0]["id"], "node-alpha");
    assert_eq!(arr[0]["kind"], "act");
    assert_eq!(arr[0]["zone"], "private");
    assert_eq!(arr[0]["capacity"], 8);
    assert_eq!(arr[0]["health"], "declared");
    assert_eq!(arr[0].as_object().unwrap().len(), 5);

    assert_eq!(arr[1]["id"], "node-beta");
    assert_eq!(arr[1]["kind"], "code-review");
    assert_eq!(arr[1]["zone"], "public");
    assert_eq!(arr[1]["capacity"], 2);
    assert_eq!(arr[1]["health"], "up");
    assert_eq!(arr[1].as_object().unwrap().len(), 5);
    assert!(arr[1].get("notes").is_none());

    // Filter by --kind, --zone, and --health together, separately, and in conflict
    for (args, expected_ids) in [
        (
            &[
                "nodes",
                "list",
                "--kind",
                "code-review",
                "--zone",
                "public",
                "--health",
                "up",
                "--json",
            ][..],
            &["node-beta"][..],
        ),
        (
            &["nodes", "list", "--kind", "code-review", "--json"][..],
            &["node-beta"][..],
        ),
        (
            &["nodes", "list", "--zone", "public", "--json"][..],
            &["node-beta"][..],
        ),
        (
            &["nodes", "list", "--health", "up", "--json"][..],
            &["node-beta"][..],
        ),
        (
            &[
                "nodes",
                "list",
                "--kind",
                "code-review",
                "--zone",
                "private",
                "--health",
                "up",
                "--json",
            ][..],
            &[][..],
        ),
    ] {
        let filtered = cain(dir.path(), args);
        assert!(filtered.status.success(), "{args:?}");
        let farr: Vec<Value> =
            serde_json::from_slice(&filtered.stdout).expect("parse filtered json");
        let ids: Vec<&str> = farr
            .iter()
            .map(|v| v["id"].as_str().expect("id string"))
            .collect();
        assert_eq!(ids, expected_ids, "{args:?}");
    }
}

#[test]
fn show_found_and_missing_human_and_json() {
    let dir = TempDir::new().unwrap();
    write_node_file(
        dir.path(),
        "alpha.toml",
        r#"
id = "node-alpha"
kind = "act"
zone = "confidential"
capacity = 3
health = "draining"
notes = "ignored"
"#,
    );

    let ok_human = cain(dir.path(), &["nodes", "show", "node-alpha"]);
    assert!(ok_human.status.success());
    assert!(ok_human.stderr.is_empty());
    let stdout = String::from_utf8(ok_human.stdout).unwrap();
    let lines: Vec<&str> = stdout.lines().collect();
    assert_eq!(
        lines,
        vec![
            "id: node-alpha",
            "kind: act",
            "zone: confidential",
            "capacity: 3",
            "health: draining",
        ]
    );

    let ok_json = cain(dir.path(), &["nodes", "show", "node-alpha", "--json"]);
    assert!(ok_json.status.success());
    let obj: Value = serde_json::from_slice(&ok_json.stdout).expect("parse show json");
    assert_eq!(obj["id"], "node-alpha");
    assert_eq!(obj["kind"], "act");
    assert_eq!(obj["zone"], "confidential");
    assert_eq!(obj["capacity"], 3);
    assert_eq!(obj["health"], "draining");
    assert_eq!(obj.as_object().unwrap().len(), 5);

    let miss_human = cain(dir.path(), &["nodes", "show", "node-missing"]);
    assert!(!miss_human.status.success());
    assert!(miss_human.stdout.is_empty());
    assert_eq!(
        String::from_utf8(miss_human.stderr).unwrap().trim(),
        "not found: node-missing"
    );

    let miss_json = cain(dir.path(), &["nodes", "show", "node-missing", "--json"]);
    assert!(!miss_json.status.success());
    assert!(miss_json.stdout.is_empty());
    let err_obj: Value = serde_json::from_slice(&miss_json.stderr).expect("parse not-found json");
    assert_eq!(err_obj["error"], "not-found");
    assert_eq!(err_obj["id"], "node-missing");
}

#[test]
fn duplicate_id_rejected_naming_both_files_and_never_lists() {
    let dir = TempDir::new().unwrap();
    write_node_file(
        dir.path(),
        "first.toml",
        r#"
id = "node-alpha"
kind = "act"
zone = "public"
capacity = 1
"#,
    );
    write_node_file(
        dir.path(),
        "second.toml",
        r#"
id = "node-alpha"
kind = "act"
zone = "private"
capacity = 2
"#,
    );

    let list = cain(dir.path(), &["nodes", "list"]);
    assert!(!list.status.success());
    assert!(list.stdout.is_empty());

    let check = cain(dir.path(), &["nodes", "check", "--json"]);
    assert!(!check.status.success());
    let v: Value = serde_json::from_slice(&check.stdout).expect("parse check failure json");
    assert_eq!(v["ok"], Value::Bool(false));
    let errors = v["errors"].as_array().expect("errors array");
    assert_eq!(errors.len(), 1);
    assert_eq!(errors[0]["kind"], "duplicate_id");
    assert_eq!(errors[0]["file"], "second.toml");
    assert_eq!(errors[0]["other_file"], "first.toml");
    assert_eq!(errors[0]["field"], "id");
}

#[test]
fn unknown_field_capacity_zero_and_bad_zone_rejected() {
    let dir = TempDir::new().unwrap();
    write_node_file(
        dir.path(),
        "01-unknown.toml",
        r#"
id = "node-alpha"
kind = "act"
zone = "public"
capacity = 1
rogue_field = "secret-value"
"#,
    );
    write_node_file(
        dir.path(),
        "02-zero-cap.toml",
        r#"
id = "node-beta"
kind = "act"
zone = "private"
capacity = 0
"#,
    );
    write_node_file(
        dir.path(),
        "03-bad-zone.toml",
        r#"
id = "node-gamma"
kind = "act"
zone = "internal-secret"
capacity = 2
"#,
    );

    let list = cain(dir.path(), &["nodes", "list", "--json"]);
    assert!(!list.status.success());
    assert!(list.stdout.is_empty());

    let check = cain(dir.path(), &["nodes", "check", "--json"]);
    assert!(!check.status.success());
    let raw_json = String::from_utf8(check.stdout.clone()).unwrap();
    assert!(!raw_json.contains("secret-value"));
    assert!(!raw_json.contains("internal-secret"));

    let v: Value = serde_json::from_slice(&check.stdout).expect("parse check failure json");
    assert_eq!(v["ok"], Value::Bool(false));
    let errors = v["errors"].as_array().expect("errors array");
    assert_eq!(errors.len(), 3);

    assert_eq!(errors[0]["kind"], "unknown_field");
    assert_eq!(errors[0]["file"], "01-unknown.toml");
    assert_eq!(errors[0]["field"], "rogue_field");

    assert_eq!(errors[1]["kind"], "invalid_capacity");
    assert_eq!(errors[1]["file"], "02-zero-cap.toml");
    assert_eq!(errors[1]["field"], "capacity");

    assert_eq!(errors[2]["kind"], "invalid_zone");
    assert_eq!(errors[2]["file"], "03-bad-zone.toml");
    assert_eq!(errors[2]["field"], "zone");
}

#[cfg(unix)]
#[test]
fn non_regular_toml_entries_are_rejected_without_hanging() {
    use std::process::Stdio;
    use std::time::{Duration, Instant};

    let dir = TempDir::new().unwrap();
    let fifo = dir.path().join("01-fifo.toml");
    let mkfifo = Command::new("mkfifo")
        .arg(&fifo)
        .status()
        .expect("run mkfifo");
    assert!(mkfifo.success(), "mkfifo failed");
    std::os::unix::fs::symlink("/dev/null", dir.path().join("02-devnull.toml")).unwrap();

    let mut child = Command::new(env!("CARGO_BIN_EXE_cain"))
        .arg("--nodes")
        .arg(dir.path())
        .args(["nodes", "check", "--json"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn cain");

    let deadline = Instant::now() + Duration::from_millis(500);
    let status = loop {
        if let Some(status) = child.try_wait().expect("try_wait") {
            break status;
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            panic!("cain hung on non-regular toml file");
        }
        std::thread::sleep(Duration::from_millis(10));
    };
    let out = child.wait_with_output().expect("collect output");
    assert!(!status.success());
    let v: Value = serde_json::from_slice(&out.stdout).expect("parse check failure json");
    assert_eq!(v["ok"], Value::Bool(false));
    let errors = v["errors"].as_array().expect("errors array");
    assert_eq!(errors.len(), 2);
    assert_eq!(errors[0]["file"], "01-fifo.toml");
    assert_eq!(errors[0]["kind"], "io_error");
    assert_eq!(errors[1]["file"], "02-devnull.toml");
    assert_eq!(errors[1]["kind"], "io_error");

    // Symlinks to regular TOML files remain accepted.
    let target_dir = TempDir::new().unwrap();
    let link_dir = TempDir::new().unwrap();
    let target = target_dir.path().join("node.toml");
    fs::write(
        &target,
        "id = \"node-link\"\nkind = \"act\"\nzone = \"public\"\ncapacity = 1\n",
    )
    .unwrap();
    std::os::unix::fs::symlink(&target, link_dir.path().join("link.toml")).unwrap();
    let ok = cain(link_dir.path(), &["nodes", "check", "--json"]);
    assert!(ok.status.success(), "symlink to regular file should load");
}
