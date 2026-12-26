//! Gives the program its icon and its version in Windows.
fn main() {
    println!("cargo:rerun-if-changed=../../packaging/masterhub.ico");
    #[cfg(windows)]
    {
        let mut resource = winresource::WindowsResource::new();
        resource
            .set_icon_with_id("../../packaging/masterhub.ico", "1")
            .set("ProductName", "MasterHub")
            .set("FileDescription", "MasterHub engine")
            .set(
                "LegalCopyright",
                "masterhub-rs contributors, MIT OR Apache-2.0",
            );
        resource
            .compile()
            .expect("the resource compiler of the Windows SDK");
    }
}
