//! The node zone is the family's zone type from `caiz`, not a local copy.

#[test]
fn a_loaded_node_carries_the_caiz_zone() {
    for zone in caiz::ALL {
        let text = format!("id = \"n\"\nkind = \"act\"\nzone = \"{zone}\"\ncapacity = 1\n");
        let node = cain::registry::load_str(&text).expect("valid node");
        let loaded: caiz::Zone = node.zone;
        assert_eq!(loaded, zone);
    }
}

#[test]
fn a_zone_written_as_a_table_is_refused() {
    let dir = tempfile::TempDir::new().expect("tempdir");
    let text = "id = \"n\"\nkind = \"act\"\nzone = { public = {} }\ncapacity = 1\n";
    std::fs::write(dir.path().join("n.toml"), text).expect("write node");
    let err = cain::registry::load(dir.path()).expect_err("a table is no zone");
    assert!(format!("{err:?}").contains("InvalidType"), "{err:?}");
}
