//! Runs the checks of the console's own JavaScript. They need Node, which the CI images have.
use std::path::Path;
use std::process::Command;

#[test]
fn modules_sit_only_where_their_contacts_meet() {
    if Command::new("node").arg("--version").output().is_err() {
        assert!(std::env::var_os("CI").is_none(), "CI has to run this");
        eprintln!("skipped: Node is not installed");
        return;
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    // A copy with a package file, so that every version of Node reads the scripts as modules.
    let copy = Path::new(env!("CARGO_TARGET_TMPDIR")).join("console");
    std::fs::create_dir_all(&copy).unwrap();
    std::fs::write(copy.join("package.json"), r#"{"type":"module"}"#).unwrap();
    for file in ["mount.js", "model.js", "deck.js", "icons.js"] {
        std::fs::copy(root.join("../../app").join(file), copy.join(file)).unwrap();
    }
    let output = Command::new("node")
        .arg(root.join("tests/console/places.mjs"))
        .arg(&copy)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    println!("{}", String::from_utf8_lossy(&output.stdout));
}
