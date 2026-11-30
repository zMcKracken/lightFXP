// SPDX-License-Identifier: GPL-3.0-or-later

//! Installable packages: a setup program for Windows, a disk image for
//! macOS, a pacman package for Arch Linux and the systems made from it.
//! None is signed with a publisher's certificate: Windows and macOS ask
//! for confirmation the first time the program is opened, and pacman
//! installs a file given to it by name without asking for a signature.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Help text for `cargo xtask package`.
pub(crate) const USAGE: &str = "\
Usage: cargo xtask package <system>

Systems:
  windows   A setup .exe for 64-bit Windows, cross-built in a Docker container (runs on Linux,
            macOS or Windows with Docker). Installs for the current user, without administrator
            rights.
  mac       LightFXP.app inside a .dmg, for the processor of the Mac it is run on. Runs on macOS
            only: Apple's tools exist nowhere else.
  linux     A pacman package (.pkg.tar.zst) for Arch Linux and the systems made from it, for the
            processor it is run on: the two programs, the entry in the applications menu, the
            icons. Runs where makepkg is. To install it: sudo pacman -U <the package>

The packages are written to target/package/. They are not signed.
";

/// The image the Windows build runs in. The name starts as the lab's do, so
/// that everything this project puts into Docker is told apart at a glance.
const WINDOWS_IMAGE: &str = "lfxplab-package-windows";
const WINDOWS_TARGET: &str = "x86_64-pc-windows-gnu";

/// Runs a `package` subcommand.
pub(crate) fn run(root: &Path, args: &[String]) -> Result<(), String> {
    match args.first().map(String::as_str) {
        Some("windows") => windows(root),
        Some("mac" | "macos") => mac(root),
        Some("linux" | "arch") => linux(root),
        Some("help" | "--help" | "-h") | None => {
            print!("{USAGE}");
            Ok(())
        }
        Some(other) => Err(format!("unknown system `{other}`\n\n{USAGE}")),
    }
}

/// The version of the workspace, from the `[workspace.package]` table.
fn workspace_version(manifest: &str) -> Option<String> {
    let table = manifest.split("[workspace.package]").nth(1)?;
    // Up to the next table.
    let table = table.split("\n[").next()?;
    table.lines().find_map(|line| {
        let (key, value) = line.split_once('=')?;
        (key.trim() == "version").then(|| value.trim().trim_matches('"').to_owned())
    })
}

/// The Rust version the workspace pins, from `rust-toolchain.toml`.
fn pinned_toolchain(file: &str) -> Option<String> {
    file.lines().find_map(|line| {
        let (key, value) = line.split_once('=')?;
        (key.trim() == "channel").then(|| value.trim().trim_matches('"').to_owned())
    })
}

fn read(path: &Path) -> Result<String, String> {
    std::fs::read_to_string(path).map_err(|error| format!("{}: {error}", path.display()))
}

fn version_of(root: &Path) -> Result<String, String> {
    workspace_version(&read(&root.join("Cargo.toml"))?)
        .ok_or_else(|| "Cargo.toml has no [workspace.package] version".to_owned())
}

/// Runs a command, showing what it prints. Fails if it does.
fn step(what: &str, command: &mut Command) -> Result<(), String> {
    println!("==> {what}");
    let status = command.status().map_err(|error| {
        format!(
            "{what}: cannot run {}: {error}",
            command.get_program().display()
        )
    })?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("{what} failed ({status})"))
    }
}

/// What a command prints, trimmed. Empty when it cannot be run.
fn output_of(command: &mut Command) -> String {
    command
        .output()
        .ok()
        .filter(|output| output.status.success())
        .map_or_default(|output| String::from_utf8_lossy(&output.stdout).trim().to_owned())
}

fn package_dir(root: &Path) -> Result<PathBuf, String> {
    let folder = root.join("target/package");
    std::fs::create_dir_all(&folder).map_err(|error| format!("{}: {error}", folder.display()))?;
    Ok(folder)
}

/// The shell script run inside the Windows build container.
fn windows_script(version: &str) -> String {
    let binaries = format!("/src/target/windows/{WINDOWS_TARGET}/release");
    let output = format!("/src/target/package/LightFXP-{version}-windows-x64-setup.exe");
    let mut script = String::from("set -eu\n");
    // The icon of the program and of the installer, from the same drawing
    // as every other size.
    script.push_str(
        "test -f assets/icon.ico || icotool -c -o assets/icon.ico \
         assets/icon-16.png assets/icon-24.png assets/icon-32.png assets/icon-48.png \
         assets/icon-64.png assets/icon-256.png\n",
    );
    let _ = writeln!(
        script,
        "cargo build --release --locked --target {WINDOWS_TARGET} \
         -p lightfxp-gui -p lightfxp-cli \
         --features lightfxp-gui/vendored-openssl,lightfxp-cli/vendored-openssl"
    );
    // Nothing but Windows itself may be needed to run the result: the
    // compiler's own libraries and OpenSSL have to be inside the programs.
    let _ = writeln!(
        script,
        "for program in lightfxp-gui.exe lightfxp.exe; do \
           if x86_64-w64-mingw32-objdump -p {binaries}/$program | grep 'DLL Name' \
                | grep -i -E 'libgcc|libstdc|libwinpthread|libssp|libssl|libcrypto|zlib1'; then \
             echo \"$program needs a library that Windows does not have\"; exit 1; \
           fi; \
         done"
    );
    let _ = writeln!(
        script,
        "makensis -V2 -DVERSION={version} -DBINARIES={binaries} -DSOURCE=/src \
         -DOUTPUT={output} packaging/windows/installer.nsi"
    );
    script
}

/// Builds the Windows installer inside a container that has the tools.
fn windows(root: &Path) -> Result<(), String> {
    let version = version_of(root)?;
    let toolchain = pinned_toolchain(&read(&root.join("rust-toolchain.toml"))?)
        .ok_or_else(|| "rust-toolchain.toml names no channel".to_owned())?;
    let packages = package_dir(root)?;
    // The build's own cargo home, so that it never writes into the image
    // or into the home of whoever runs it.
    let cargo_home = packages.join("cargo-home");
    std::fs::create_dir_all(&cargo_home)
        .map_err(|error| format!("{}: {error}", cargo_home.display()))?;

    step(
        "Building the image with the Windows toolchain",
        Command::new("docker")
            .args(["build", "--tag", WINDOWS_IMAGE, "--build-arg"])
            .arg(format!("RUST_VERSION={toolchain}"))
            .arg(root.join("packaging/windows")),
    )?;

    let mut run = Command::new("docker");
    run.args(["run", "--rm"]);
    // As the owner of the sources, so that what is built belongs to them.
    let (user, group) = (
        output_of(Command::new("id").arg("-u")),
        output_of(Command::new("id").arg("-g")),
    );
    if !user.is_empty() && !group.is_empty() {
        run.arg("--user").arg(format!("{user}:{group}"));
    }
    run.arg("--volume")
        .arg(format!("{}:/src", root.display()))
        .arg("--volume")
        .arg(format!("{}:/cargo", cargo_home.display()))
        .args(["--env", "CARGO_HOME=/cargo", "--env", "HOME=/tmp"])
        .args(["--env", "CARGO_TARGET_DIR=/src/target/windows"])
        // The assembler for the TLS library comes with the image.
        .args(["--env", "AWS_LC_SYS_PREBUILT_NASM=0"])
        .arg(WINDOWS_IMAGE)
        .args(["sh", "-c", &windows_script(&version)]);
    step("Building LightFXP for Windows and its installer", &mut run)?;

    let installer = packages.join(format!("LightFXP-{version}-windows-x64-setup.exe"));
    let size = std::fs::metadata(&installer)
        .map_err(|error| format!("{}: {error}", installer.display()))?
        .len();
    println!(
        "==> {} ({}.{} MB), not signed",
        installer.display(),
        size / 1_048_576,
        size % 1_048_576 * 10 / 1_048_576
    );
    Ok(())
}

/// The `Info.plist` of the application bundle.
fn info_plist(version: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleName</key>
    <string>LightFXP</string>
    <key>CFBundleDisplayName</key>
    <string>LightFXP</string>
    <key>CFBundleIdentifier</key>
    <string>org.lightfxp.LightFXP</string>
    <key>CFBundleExecutable</key>
    <string>LightFXP</string>
    <key>CFBundleIconFile</key>
    <string>LightFXP</string>
    <key>CFBundlePackageType</key>
    <string>APPL</string>
    <key>CFBundleShortVersionString</key>
    <string>{version}</string>
    <key>CFBundleVersion</key>
    <string>{version}</string>
    <key>CFBundleInfoDictionaryVersion</key>
    <string>6.0</string>
    <key>LSMinimumSystemVersion</key>
    <string>11.0</string>
    <key>LSApplicationCategoryType</key>
    <string>public.app-category.utilities</string>
    <key>NSHighResolutionCapable</key>
    <true/>
</dict>
</plist>
"#
    )
}

/// The files of an icon set, as `iconutil` wants them named, and the size
/// in pixels of the drawing each is made from.
const ICONSET: [(&str, u32); 9] = [
    ("icon_16x16.png", 16),
    ("icon_16x16@2x.png", 32),
    ("icon_32x32.png", 32),
    ("icon_32x32@2x.png", 64),
    ("icon_128x128.png", 128),
    ("icon_128x128@2x.png", 256),
    ("icon_256x256.png", 256),
    ("icon_256x256@2x.png", 512),
    ("icon_512x512.png", 512),
];

fn copy(from: &Path, to: &Path) -> Result<(), String> {
    std::fs::copy(from, to)
        .map(drop)
        .map_err(|error| format!("{} -> {}: {error}", from.display(), to.display()))
}

fn fresh_dir(path: &Path) -> Result<(), String> {
    if path.exists() {
        std::fs::remove_dir_all(path).map_err(|error| format!("{}: {error}", path.display()))?;
    }
    std::fs::create_dir_all(path).map_err(|error| format!("{}: {error}", path.display()))
}

/// Builds `LightFXP.app` and wraps it in a disk image. macOS only.
fn mac(root: &Path) -> Result<(), String> {
    if !cfg!(target_os = "macos") {
        return Err(
            "the macOS package can only be made on a Mac: the tools that make an application \
             bundle and a disk image (iconutil, codesign, hdiutil) come with macOS alone.\n\
             On a Mac with Rust installed: cargo xtask package mac"
                .to_owned(),
        );
    }
    let version = version_of(root)?;
    let packages = package_dir(root)?;
    let machine = output_of(Command::new("uname").arg("-m"));
    let processor = if machine == "arm64" { "arm64" } else { "x64" };

    step(
        "Building LightFXP",
        Command::new("cargo").current_dir(root).args([
            "build",
            "--release",
            "--locked",
            "-p",
            "lightfxp-gui",
            "-p",
            "lightfxp-cli",
            "--features",
            "lightfxp-gui/vendored-openssl,lightfxp-cli/vendored-openssl",
        ]),
    )?;

    // The bundle: the program, its icon, and what macOS reads about it.
    let staging = packages.join("mac");
    fresh_dir(&staging)?;
    let contents = staging.join("LightFXP.app/Contents");
    let (programs, resources) = (contents.join("MacOS"), contents.join("Resources"));
    for folder in [&programs, &resources] {
        std::fs::create_dir_all(folder)
            .map_err(|error| format!("{}: {error}", folder.display()))?;
    }
    let built = root.join("target/release");
    copy(&built.join("lightfxp-gui"), &programs.join("LightFXP"))?;
    // The disks of a Mac do not tell `LightFXP` from `lightfxp`: the
    // command-line program goes in under a name of its own.
    copy(&built.join("lightfxp"), &programs.join("lightfxp-cli"))?;
    copy(&root.join("LICENSE"), &resources.join("LICENSE"))?;
    std::fs::write(contents.join("Info.plist"), info_plist(&version))
        .map_err(|error| format!("Info.plist: {error}"))?;

    let iconset = staging.join("LightFXP.iconset");
    fresh_dir(&iconset)?;
    for (name, pixels) in ICONSET {
        copy(
            &root.join(format!("assets/icon-{pixels}.png")),
            &iconset.join(name),
        )?;
    }
    step(
        "Making the icon",
        Command::new("iconutil")
            .args(["--convert", "icns", "--output"])
            .arg(resources.join("LightFXP.icns"))
            .arg(&iconset),
    )?;
    std::fs::remove_dir_all(&iconset).map_err(|error| format!("{}: {error}", iconset.display()))?;

    // Not a publisher's signature: the mark every program needs to start
    // at all on Apple's own processors, which anyone can make.
    step(
        "Sealing the bundle (ad hoc, no certificate)",
        Command::new("codesign")
            .args(["--force", "--deep", "--sign", "-"])
            .arg(staging.join("LightFXP.app")),
    )?;

    // The disk image shows the application beside the folder to drag it to.
    #[cfg(unix)]
    std::os::unix::fs::symlink("/Applications", staging.join("Applications"))
        .map_err(|error| format!("Applications link: {error}"))?;
    let image = packages.join(format!("LightFXP-{version}-macos-{processor}.dmg"));
    step(
        "Making the disk image",
        Command::new("hdiutil")
            .args(["create", "-volname", "LightFXP", "-srcfolder"])
            .arg(&staging)
            .args(["-ov", "-format", "UDZO"])
            .arg(&image),
    )?;
    println!(
        "==> {}, not signed by a publisher: to open it the first time, right-click the \
         application and choose Open",
        image.display()
    );
    Ok(())
}

/// The sizes of the icon installed for the applications menu.
const LINUX_ICONS: [u32; 8] = [16, 24, 32, 48, 64, 128, 256, 512];

/// What the applications menu reads about the program. Its file is named
/// after the identifier the window gives itself (`lightfxp`), which is how
/// a Wayland compositor finds the icon of a window.
fn desktop_entry() -> String {
    "\
[Desktop Entry]
Type=Application
Name=LightFXP
GenericName=FTP Client
GenericName[it]=Client FTP
GenericName[es]=Cliente FTP
GenericName[fr]=Client FTP
GenericName[de]=FTP-Client
GenericName[ru]=FTP-клиент
Comment=FTP, FTPS, SFTP and site-to-site (FXP) client
Comment[it]=Client FTP, FTPS, SFTP e da sito a sito (FXP)
Comment[es]=Cliente FTP, FTPS, SFTP y de sitio a sitio (FXP)
Comment[fr]=Client FTP, FTPS, SFTP et de site à site (FXP)
Comment[de]=Client für FTP, FTPS, SFTP und Server-zu-Server-Übertragung (FXP)
Comment[ru]=Клиент FTP, FTPS, SFTP и передачи с сайта на сайт (FXP)
Exec=lightfxp-gui
Icon=lightfxp
Terminal=false
Categories=Network;FileTransfer;
Keywords=ftp;ftps;sftp;fxp;glftpd;
StartupWMClass=lightfxp
StartupNotify=true
"
    .to_owned()
}

/// The recipe makepkg follows. Nothing is built or fetched by it: the
/// programs are built before, with the versions the lock file pins, and
/// the recipe only puts the files where they belong.
fn pkgbuild(version: &str, machine: &str, depends: &[String]) -> String {
    let depends: Vec<String> = depends.iter().map(|name| format!("'{name}'")).collect();
    let sizes: Vec<String> = LINUX_ICONS.iter().map(ToString::to_string).collect();
    format!(
        "\
pkgname=lightfxp
pkgver={version}
pkgrel=1
pkgdesc='FTP, FTPS, SFTP and site-to-site (FXP) client'
arch=('{machine}')
license=('GPL-3.0-or-later')
depends=({depends})
optdepends=('vulkan-icd-loader: drawing with Vulkan'
            'libglvnd: drawing with OpenGL'
            'wayland: Wayland sessions'
            'libxkbcommon: keyboard layouts'
            'libx11: X11 sessions')
# The programs come stripped of nothing they need; no separate debug package.
options=('!debug')

package() {{
  install -Dm755 \"$startdir/lightfxp-gui\" \"$pkgdir/usr/bin/lightfxp-gui\"
  install -Dm755 \"$startdir/lightfxp\" \"$pkgdir/usr/bin/lightfxp\"
  install -Dm644 \"$startdir/lightfxp.desktop\" \\
    \"$pkgdir/usr/share/applications/lightfxp.desktop\"
  for size in {sizes}; do
    install -Dm644 \"$startdir/icon-$size.png\" \\
      \"$pkgdir/usr/share/icons/hicolor/${{size}}x${{size}}/apps/lightfxp.png\"
  done
  install -Dm644 \"$startdir/icon.svg\" \\
    \"$pkgdir/usr/share/icons/hicolor/scalable/apps/lightfxp.svg\"
  install -Dm644 \"$startdir/LICENSE\" \"$pkgdir/usr/share/licenses/lightfxp/LICENSE\"
}}
",
        depends = depends.join(" "),
        sizes = sizes.join(" "),
    )
}

/// The libraries a program is linked against, as `ldd` prints them: the
/// path of each one that has a path.
fn linked_libraries(ldd: &str) -> Vec<String> {
    ldd.lines()
        .filter_map(|line| line.split_once("=>"))
        .filter_map(|(_, found)| found.split_whitespace().next())
        .filter(|path| path.starts_with('/'))
        .map(str::to_owned)
        .collect()
}

/// The packages the programs need to run: the ones that own the libraries
/// they are linked against on this system, and the icon theme the icons
/// are installed into.
fn packages_needed(programs: &[PathBuf]) -> Result<Vec<String>, String> {
    let mut needed = vec!["hicolor-icon-theme".to_owned()];
    for program in programs {
        let linked = output_of(Command::new("ldd").arg(program));
        for library in linked_libraries(&linked) {
            let owner = output_of(Command::new("pacman").args(["-Qqo", &library]));
            if owner.is_empty() {
                return Err(format!(
                    "{} needs {library}, which no installed package owns",
                    program.display()
                ));
            }
            needed.push(owner);
        }
    }
    needed.sort();
    needed.dedup();
    Ok(needed)
}

fn linux(root: &Path) -> Result<(), String> {
    let has_makepkg = Command::new("makepkg")
        .arg("--version")
        .output()
        .is_ok_and(|output| output.status.success());
    if !cfg!(target_os = "linux") || !has_makepkg {
        return Err(
            "the pacman package is made with makepkg, which comes with Arch Linux and the \
             systems made from it (Omarchy, Manjaro, EndeavourOS).\n\
             There, with Rust installed: cargo xtask package linux"
                .to_owned(),
        );
    }
    let version = version_of(root)?;
    let packages = package_dir(root)?;
    let machine = output_of(Command::new("uname").arg("-m"));

    step(
        "Building LightFXP",
        Command::new("cargo").current_dir(root).args([
            "build",
            "--release",
            "--locked",
            "-p",
            "lightfxp-gui",
            "-p",
            "lightfxp-cli",
        ]),
    )?;

    // Everything the recipe installs, side by side with it.
    let staging = packages.join("linux");
    fresh_dir(&staging)?;
    let built = root.join("target/release");
    let programs = [staging.join("lightfxp-gui"), staging.join("lightfxp")];
    copy(&built.join("lightfxp-gui"), &programs[0])?;
    copy(&built.join("lightfxp"), &programs[1])?;
    for pixels in LINUX_ICONS {
        let icon = format!("icon-{pixels}.png");
        copy(&root.join("assets").join(&icon), &staging.join(&icon))?;
    }
    copy(&root.join("assets/icon.svg"), &staging.join("icon.svg"))?;
    copy(&root.join("LICENSE"), &staging.join("LICENSE"))?;
    let write = |name: &str, text: String| {
        let path = staging.join(name);
        std::fs::write(&path, text).map_err(|error| format!("{}: {error}", path.display()))
    };
    write("lightfxp.desktop", desktop_entry())?;
    write(
        "PKGBUILD",
        pkgbuild(&version, &machine, &packages_needed(&programs)?),
    )?;

    // What is needed to run is checked when the package is installed, not
    // here: nothing is compiled by makepkg.
    step(
        "Making the package",
        Command::new("makepkg")
            .current_dir(&staging)
            .args(["--force", "--nodeps", "--noconfirm"])
            .env("PKGDEST", &packages)
            .env("PKGEXT", ".pkg.tar.zst"),
    )?;
    let package = packages.join(format!("lightfxp-{version}-1-{machine}.pkg.tar.zst"));
    if !package.is_file() {
        return Err(format!("makepkg did not write {}", package.display()));
    }
    println!(
        "==> {}\n    To install it: sudo pacman -U {}\n    To remove it:  sudo pacman -R lightfxp",
        package.display(),
        package.display()
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pacman_recipe_installs_both_programs_the_menu_entry_the_icons_and_the_licence() {
        let recipe = pkgbuild(
            "1.2.3",
            "x86_64",
            &["glibc".to_owned(), "openssl".to_owned()],
        );
        assert!(recipe.contains("pkgname=lightfxp\npkgver=1.2.3\npkgrel=1\n"));
        assert!(recipe.contains("arch=('x86_64')"));
        assert!(recipe.contains("license=('GPL-3.0-or-later')"));
        assert!(recipe.contains("depends=('glibc' 'openssl')"));
        for installed in [
            "\"$pkgdir/usr/bin/lightfxp-gui\"",
            "\"$pkgdir/usr/bin/lightfxp\"",
            "\"$pkgdir/usr/share/applications/lightfxp.desktop\"",
            "\"$pkgdir/usr/share/icons/hicolor/${size}x${size}/apps/lightfxp.png\"",
            "\"$pkgdir/usr/share/icons/hicolor/scalable/apps/lightfxp.svg\"",
            "\"$pkgdir/usr/share/licenses/lightfxp/LICENSE\"",
        ] {
            assert!(recipe.contains(installed), "{installed}");
        }
        assert!(recipe.contains("for size in 16 24 32 48 64 128 256 512; do"));
        // Nothing is downloaded or compiled by the recipe.
        for absent in ["source=", "build()", "cargo", "curl", "http"] {
            assert!(!recipe.contains(absent), "{absent}");
        }
    }

    #[test]
    fn the_menu_entry_starts_the_program_and_carries_the_identifier_of_its_window() {
        let entry = desktop_entry();
        assert!(entry.starts_with("[Desktop Entry]\n"));
        for line in [
            "Type=Application",
            "Name=LightFXP",
            "Exec=lightfxp-gui",
            "Icon=lightfxp",
            "Terminal=false",
            "Categories=Network;FileTransfer;",
            "StartupWMClass=lightfxp",
        ] {
            assert!(entry.lines().any(|found| found == line), "{line}");
        }
        // The six languages of the interface.
        assert_eq!(entry.matches("Comment").count(), 6);
        // Every line is a key and a value, or the heading.
        assert!(entry.lines().skip(1).all(|line| {
            line.split_once('=')
                .is_some_and(|(key, value)| !key.is_empty() && !value.is_empty())
        }));
    }

    #[test]
    fn the_libraries_a_program_is_linked_against_are_read_from_ldd() {
        let ldd = "\tlinux-vdso.so.1 (0x00007ffd0a5f2000)\n\
                   \tlibssl.so.3 => /usr/lib/libssl.so.3 (0x00007f1c2a000000)\n\
                   \tlibm.so.6 => /usr/lib/libm.so.6 (0x00007f1c29f00000)\n\
                   \tlibmissing.so.1 => not found\n\
                   \t/lib64/ld-linux-x86-64.so.2 => /usr/lib64/ld-linux-x86-64.so.2 (0x0)\n";
        assert_eq!(
            linked_libraries(ldd),
            [
                "/usr/lib/libssl.so.3",
                "/usr/lib/libm.so.6",
                "/usr/lib64/ld-linux-x86-64.so.2"
            ]
        );
        assert!(linked_libraries("\tstatically linked\n").is_empty());
    }

    #[test]
    fn this_workspace_has_what_the_linux_package_is_made_from() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        for pixels in LINUX_ICONS {
            assert!(
                root.join(format!("assets/icon-{pixels}.png")).is_file(),
                "the {pixels} pixel icon"
            );
        }
        assert!(root.join("assets/icon.svg").is_file());
        // The window says who it is with the name the menu entry is filed under.
        let window = read(&root.join("crates/lightfxp-gui/src/main.rs")).unwrap();
        assert!(window.contains(".with_app_id(\"lightfxp\")"));
    }

    #[test]
    fn the_version_and_the_toolchain_are_read_from_the_workspace() {
        let manifest = "[workspace]\nmembers = []\n\n[workspace.package]\nversion = \"1.2.3\"\n\
                        edition = \"2024\"\n\n[workspace.lints.rust]\nversion = \"no\"\n";
        assert_eq!(workspace_version(manifest).as_deref(), Some("1.2.3"));
        assert_eq!(workspace_version("[package]\nversion = \"9\"\n"), None);
        assert_eq!(
            workspace_version(
                "[workspace.package]\nedition = \"2024\"\n[other]\nversion = \"9\"\n"
            ),
            None,
            "a version in another table is not the workspace's"
        );
        assert_eq!(
            pinned_toolchain("[toolchain]\nchannel = \"1.100.0\"\ncomponents = []\n").as_deref(),
            Some("1.100.0")
        );
        assert_eq!(pinned_toolchain("[toolchain]\n"), None);
    }

    #[test]
    fn this_workspace_has_what_the_packages_are_made_from() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        let version = version_of(root).unwrap();
        assert!(version.split('.').count() == 3, "{version}");
        assert!(pinned_toolchain(&read(&root.join("rust-toolchain.toml")).unwrap()).is_some());
        for (_, pixels) in ICONSET {
            assert!(
                root.join(format!("assets/icon-{pixels}.png")).is_file(),
                "the {pixels} pixel icon"
            );
        }
        for file in [
            "LICENSE",
            "packaging/windows/Dockerfile",
            "packaging/windows/installer.nsi",
        ] {
            assert!(root.join(file).is_file(), "{file}");
        }
    }

    #[test]
    fn the_bundle_says_what_it_is() {
        let plist = info_plist("1.2.3");
        assert!(plist.starts_with("<?xml"));
        assert_eq!(plist.matches("<string>1.2.3</string>").count(), 2);
        assert!(plist.contains("<string>org.lightfxp.LightFXP</string>"));
        // The names here are the names of the files put in the bundle.
        assert!(plist.contains("<key>CFBundleExecutable</key>\n    <string>LightFXP</string>"));
        assert!(plist.contains("<key>CFBundleIconFile</key>\n    <string>LightFXP</string>"));
        assert_eq!(
            plist.matches("<key>").count(),
            plist.matches("</key>").count()
        );
        assert!(plist.trim_end().ends_with("</plist>"));
    }

    #[test]
    fn the_windows_build_makes_both_programs_and_refuses_stray_libraries() {
        let script = windows_script("1.2.3");
        assert!(
            script.starts_with("set -eu\n"),
            "a step that fails stops the build"
        );
        assert!(script.contains("-p lightfxp-gui -p lightfxp-cli"));
        assert!(script.contains("--locked"), "the versions that were tested");
        assert!(
            script.contains("lightfxp-gui/vendored-openssl,lightfxp-cli/vendored-openssl"),
            "OpenSSL built in"
        );
        assert!(script.contains("LightFXP-1.2.3-windows-x64-setup.exe"));
        assert!(script.contains("needs a library that Windows does not have"));
        let installer = script.find("makensis").unwrap();
        assert!(script.find("cargo build").unwrap() < installer);
        assert!(script.find("objdump").unwrap() < installer);
    }

    #[test]
    fn the_macos_package_says_where_it_can_be_made() {
        if !cfg!(target_os = "macos") {
            let error = mac(Path::new("/nonexistent")).unwrap_err();
            assert!(error.contains("only be made on a Mac"), "{error}");
            assert!(error.contains("cargo xtask package mac"), "{error}");
        }
        assert!(run(Path::new("/nonexistent"), &["solaris".to_owned()]).is_err());
        assert!(
            run(Path::new("/nonexistent"), &[]).is_ok(),
            "no system: the help"
        );
    }
}
