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
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR"));
    // The second one has the numbers of the three knobs the other way round, by changing one line.
    let copies = [folder.join("console"), folder.join("console-knobs")];
    for (reversed, copy) in copies.iter().enumerate() {
        std::fs::create_dir_all(copy).unwrap();
        std::fs::write(copy.join("package.json"), r#"{"type":"module"}"#).unwrap();
        for file in [
            "app.css",
            "lang.js",
            "mount.js",
            "boards.js",
            "key-art.js",
            "dial-art.js",
            "motion-art.js",
            "skins.js",
            "pictures.js",
            "model.js",
            "deck.js",
            "icons.js",
            "device-spec.json",
            "device-svg.js",
        ] {
            let mut text = std::fs::read_to_string(root.join("../../app").join(file)).unwrap();
            if reversed == 1 && file == "model.js" {
                let start = text.find("KNOB_PLACES = ").unwrap();
                let end = start + text[start..].find(';').unwrap();
                text.insert_str(end, ".reverse()");
            }
            std::fs::write(copy.join(file), text).unwrap();
        }
        std::fs::create_dir_all(copy.join("ai-art")).unwrap();
        for file in std::fs::read_dir(root.join("../../app/ai-art")).unwrap() {
            let file = file.unwrap();
            std::fs::copy(file.path(), copy.join("ai-art").join(file.file_name())).unwrap();
        }
    }
    let output = Command::new("node")
        .arg(root.join("tests/console/places.mjs"))
        .args(&copies)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    println!("{}", String::from_utf8_lossy(&output.stdout));
    for script in ["boards.mjs", "art.mjs"] {
        let output = Command::new("node")
            .arg(root.join("tests/console").join(script))
            .arg(&copies[0])
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{script}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
}

/// The engine has to find the picture that the page drew for a key.
#[test]
fn page_and_engine_agree_on_the_picture_of_a_key() {
    use hub_daemon::pictures::{look_of, moved_face, BLOCKS};
    use hub_flow::Gesture;
    if Command::new("node").arg("--version").output().is_err() {
        assert!(std::env::var_os("CI").is_none(), "CI has to run this");
        return;
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let copy = Path::new(env!("CARGO_TARGET_TMPDIR")).join("console-looks");
    std::fs::create_dir_all(&copy).unwrap();
    std::fs::write(copy.join("package.json"), r#"{"type":"module"}"#).unwrap();
    for file in ["lang.js", "model.js", "device-spec.json"] {
        std::fs::copy(root.join("../../app").join(file), copy.join(file)).unwrap();
    }
    let output = Command::new("node")
        .arg(root.join("tests/console/looks.mjs"))
        .arg(&copy)
        .output()
        .unwrap();
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{error}");
    let page: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(page["blocks"], serde_json::json!(BLOCKS.as_slice()));
    let bindings = page["bindings"].as_array().unwrap();
    assert!(bindings.len() > 80);
    for pair in bindings {
        let binding: hub_flow::Binding = serde_json::from_value(pair[0].clone()).unwrap();
        assert_eq!(pair[1], look_of(&binding, ""), "{binding:?}");
    }
    let pages = page["pages"].as_array().unwrap();
    assert_eq!(pages.len(), 8);
    for pair in pages {
        let page = serde_json::json!({"id": "a", "name": "A", "bindings": pair[0]});
        let page: hub_flow::Profile = serde_json::from_value(page).unwrap();
        let ways = [
            Gesture::Increase,
            Gesture::Decrease,
            Gesture::Press,
            Gesture::HoldIncrease,
            Gesture::HoldDecrease,
        ];
        let looks = ways.map(|way| moved_face(&page, way).map(|face| look_of(&face, "")));
        assert_eq!(pair[1], serde_json::json!(looks), "{page:?}");
    }
}
