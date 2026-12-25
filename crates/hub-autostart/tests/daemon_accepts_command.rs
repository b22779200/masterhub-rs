//! The startup command and the options of the daemon are in two crates. This notices when
//! one of them changes without the other.

use hub_autostart::{AutostartManager, MemoryRegistry, DAEMON_ARGS};
use hub_daemon::server::ServeOptions;
use std::path::{Path, PathBuf};

#[test]
fn the_daemon_understands_what_autostart_writes() {
    let config = r"D:\hub\profiles.json";
    let program = Path::new(r"C:\hub\hub-daemon.exe");
    let manager =
        AutostartManager::new(MemoryRegistry::new(), program, Some(Path::new(config))).unwrap();
    // No spaces in these paths, so the parts can be told apart without the Windows rules.
    let parts: Vec<String> = manager.command().split(' ').map(String::from).collect();
    // `main` looks for `--serve` in the first place and passes on the rest.
    assert_eq!(parts[1], "--serve");
    assert_eq!(parts[1..5], DAEMON_ARGS);
    let options = ServeOptions::parse(&parts[2..]).unwrap();
    assert!(options.native && options.tray);
    assert_eq!(options.path, PathBuf::from(config));
}
