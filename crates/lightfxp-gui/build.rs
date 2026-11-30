// SPDX-License-Identifier: GPL-3.0-or-later

//! On Windows a program's icon and version are resources linked into it:
//! what Explorer, the taskbar and the installer show. Everywhere else there
//! is nothing to do.

fn main() {
    println!("cargo:rerun-if-changed=../../assets/icon.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let mut resources = winresource::WindowsResource::new();
    resources
        .set_icon("../../assets/icon.ico")
        .set("ProductName", "LightFXP")
        .set("FileDescription", "LightFXP")
        .set("LegalCopyright", "GPL-3.0-or-later");
    if let Err(error) = resources.compile() {
        // Without the resource the program works and only lacks its icon:
        // say so and go on rather than fail the whole build.
        println!("cargo:warning=the Windows icon was not embedded: {error}");
    }
}
