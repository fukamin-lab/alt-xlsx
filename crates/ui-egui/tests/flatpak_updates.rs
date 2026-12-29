//! Printing needs network access. This build disables host update helpers.
fn finish_args(manifest: &str) -> Vec<&str> {
    manifest
        .split("finish-args:")
        .nth(1)
        .unwrap_or_default()
        .lines()
        .take_while(|line| line.is_empty() || line.starts_with(' ') || line.starts_with('#'))
        .filter_map(|line| line.trim().strip_prefix("- "))
        .map(|arg| arg.trim_matches(['\'', '"']))
        .collect()
}

#[test]
fn flatpak_update_permissions() {
    let manifests = [
        include_str!("../../../packaging/linux/flatpak/io.github.fukaminlab.altxlsx.bundle.yml"),
        include_str!("../../../packaging/linux/flatpak/io.github.fukaminlab.altxlsx.yml"),
    ];
    let args = manifests.map(finish_args);
    assert_eq!(args[0], args[1], "source and release permissions must agree");
    for permissions in args {
        assert!(permissions.contains(&"--share=network"), "remote printing needs network access");
        assert!(!permissions.contains(&"--talk-name=org.freedesktop.Flatpak"), "host updates are disabled");
    }
}
