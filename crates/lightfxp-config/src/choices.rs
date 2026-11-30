// SPDX-License-Identifier: GPL-3.0-or-later

//! The value types of settings that are a choice among a few alternatives.
//!
//! Variant names follow FlashFXP's wording where it has one; in files they
//! are written in kebab-case.

use serde::{Deserialize, Serialize};

/// Declares a choice: a field-less enum written in kebab-case, with a default.
macro_rules! choice {
    (
        $(#[$meta:meta])*
        $name:ident { $( $(#[$variant_meta:meta])* $variant:ident ),+ $(,)? }
    ) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
        #[serde(rename_all = "kebab-case")]
        pub enum $name { $( $(#[$variant_meta])* $variant, )+ }

        impl $name {
            /// Every alternative, in the order shown to the user.
            pub const ALL: &'static [Self] = &[ $( Self::$variant ),+ ];
        }

        impl $crate::describe::Describe for $name {
            fn kind() -> $crate::describe::Kind {
                $crate::describe::Kind::Choice(
                    Self::ALL.iter().map($crate::describe::name_in_files).collect(),
                )
            }
        }
    };
}

choice! {
    /// FlashFXP "Connection Type".
    ConnectionType {
        /// FTP without encryption.
        Ftp,
        /// FTP using Explicit SSL (AUTH TLS).
        #[default]
        FtpExplicitTls,
        /// FTP using Explicit SSL (AUTH SSL).
        FtpExplicitSsl,
        /// FTP using Implicit SSL.
        FtpImplicit,
        /// SFTP over SSH.
        Sftp,
    }
}

impl ConnectionType {
    /// The port used when a site names none.
    #[must_use]
    pub const fn default_port(self) -> u16 {
        match self {
            Self::Ftp | Self::FtpExplicitTls | Self::FtpExplicitSsl => 21,
            Self::FtpImplicit => 990,
            Self::Sftp => 22,
        }
    }

    /// Whether the control connection is encrypted.
    #[must_use]
    pub const fn is_encrypted(self) -> bool {
        !matches!(self, Self::Ftp)
    }
}

choice! {
    /// FlashFXP "Login Type".
    LoginType {
        /// User name and stored password.
        #[default]
        Normal,
        /// `anonymous`, with the e-mail address from the general settings as password.
        Anonymous,
        /// Ask for the password when connecting.
        Prompt,
        /// Public key (SFTP) or client certificate (FTPS).
        Key,
        /// Public key held by an SSH agent.
        Agent,
    }
}

/// FlashFXP "Proxy Server" of a site.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ProxyChoice {
    /// The proxy chosen in the preferences.
    #[default]
    Global,
    /// A direct connection, whatever the preferences say.
    None,
    /// The proxy profile of this name.
    Named(String),
}

/// FlashFXP "Time Zone" of a site: how to read the dates of a listing.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum TimeZone {
    /// Work it out from the server (`MDTM` against the listing).
    #[default]
    Auto,
    /// The server's clock is this many minutes east of UTC.
    OffsetMinutes(i16),
}

choice! {
    /// FlashFXP "Synchronized Browsing" of a bookmark.
    BookmarkSync {
        /// As the site says.
        #[default]
        Default,
        /// Always on for this bookmark.
        Enabled,
        /// Always off for this bookmark.
        Disabled,
    }
}

choice! {
    /// FlashFXP "List command".
    ListCommand {
        /// Auto Detect.
        #[default]
        Auto,
        /// `LIST` over a data connection.
        List,
        /// `MLSD` over a data connection.
        Mlsd,
        /// `STAT -l` over the control connection.
        StatL,
    }
}

/// FlashFXP "List Parameters".
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ListParameters {
    /// No parameters: a bare `LIST`.
    Default,
    /// Show Hidden files (`-al`).
    #[default]
    ShowHidden,
    /// Custom parameters, sent as typed.
    Custom(String),
}

impl ListParameters {
    /// The text placed after `LIST` or `STAT`.
    #[must_use]
    pub fn flags(&self) -> &str {
        match self {
            Self::Default => "",
            Self::ShowHidden => "-al",
            Self::Custom(flags) => flags,
        }
    }
}

choice! {
    /// FlashFXP "Data Connection Mode".
    DataMode {
        /// Passive Mode (PASV).
        #[default]
        Passive,
        /// Active Mode (PORT).
        Active,
    }
}

choice! {
    /// FlashFXP "Resume Support".
    ResumeSupport {
        /// Auto detect.
        #[default]
        Auto,
        /// Always use `REST`.
        Yes,
        /// Never resume.
        No,
    }
}

choice! {
    /// FlashFXP "Character Encoding".
    CharacterEncoding {
        /// Detect UTF-8, fall back to the system code page.
        #[default]
        Auto,
        /// The system code page.
        Ansi,
        /// UTF-8.
        Utf8,
    }
}

choice! {
    /// FlashFXP "Use site IP for passive mode connections", a three-state box.
    PassiveAddress {
        /// Decide from the address the server announces.
        #[default]
        Auto,
        /// Always connect to the site's own address.
        SiteAddress,
        /// Always connect to the announced address.
        Announced,
    }
}

choice! {
    /// FlashFXP "Keep Alives Command".
    KeepAliveCommand {
        /// `NOOP`.
        #[default]
        Noop,
        /// `PWD`.
        Pwd,
        /// `LIST`, which opens a data connection.
        List,
        /// `CWD` to the current directory.
        Cwd,
        /// `LIST` and update the pane.
        Refresh,
    }
}

/// FlashFXP "TCP/IP Buffer Size".
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum BufferSize {
    /// Leave the operating system's default.
    #[default]
    Default,
    /// Let the operating system tune it.
    Auto,
    /// A fixed size in kilobytes, from 4 to 1024.
    Kilobytes(u32),
}

choice! {
    /// FlashFXP "Filename Case Conversion".
    CaseConversion {
        /// Don't convert.
        #[default]
        None,
        /// Lowercase.
        Lower,
        /// Uppercase.
        Upper,
        /// First letter uppercase.
        FirstUpper,
    }
}

choice! {
    /// FlashFXP "Site to site method".
    SiteToSiteMethod {
        /// Direct (FXP).
        #[default]
        Direct,
        /// Indirect (protocol independent): through this computer.
        Indirect,
    }
}

choice! {
    /// The lowest TLS version a site may negotiate. Versions below 1.2 need
    /// the legacy backend and mark the site as legacy.
    TlsFloor {
        /// TLS 1.0.
        Tls10,
        /// TLS 1.1.
        Tls11,
        /// TLS 1.2.
        #[default]
        Tls12,
        /// TLS 1.3.
        Tls13,
    }
}

choice! {
    /// FlashFXP "Protocol version" for SFTP.
    SftpVersion {
        /// Negotiate.
        #[default]
        Auto,
        /// Version 2.
        V2,
        /// Version 3.
        V3,
        /// Version 4.
        V4,
        /// Version 5.
        V5,
        /// Version 6.
        V6,
    }
}

choice! {
    /// When `PRET` is sent. A LightFXP extension: FlashFXP sends it on its own
    /// when the server announces it.
    Pret {
        /// When the server announces or is known to need it.
        #[default]
        Auto,
        /// Always.
        Always,
        /// Never.
        Never,
    }
}

choice! {
    /// FlashFXP "Transfer Mode".
    TransferMode {
        /// ASCII for names in the ASCII filter, binary otherwise.
        #[default]
        Auto,
        /// Always binary.
        Binary,
        /// Always ASCII.
        Ascii,
    }
}

choice! {
    /// FlashFXP "On Transfer Complete".
    OnComplete {
        /// Idle.
        #[default]
        Idle,
        /// Disconnect Site(s).
        Disconnect,
        /// Quit the application.
        Quit,
        /// Turn off computer.
        ShutDown,
        /// Log off computer.
        LogOff,
        /// Hibernate (if supported).
        Hibernate,
        /// Sleep (if supported).
        Sleep,
    }
}

choice! {
    /// FlashFXP "Drag Drop" and similar: what an action on files does.
    FileAction {
        /// Nothing.
        Nothing,
        /// Add to the queue.
        Queue,
        /// Add to the queue and start it.
        #[default]
        Transfer,
        /// View the file.
        View,
        /// Edit the file.
        Edit,
        /// Open the file with its program (local files only).
        Execute,
    }
}

choice! {
    /// FlashFXP "Drag Drop > Local to Local".
    LocalDrop {
        /// Move.
        #[default]
        Move,
        /// Copy.
        Copy,
    }
}

choice! {
    /// FlashFXP "Mouse Click: Double Click > Queue List".
    QueueDoubleClick {
        /// Nothing.
        #[default]
        Nothing,
        /// Open source folder.
        OpenSource,
        /// Open target folder.
        OpenTarget,
        /// Open source and target folders.
        OpenBoth,
    }
}

choice! {
    /// FlashFXP "URL Clipboard Monitor".
    ClipboardMonitor {
        /// Off.
        Off,
        /// On.
        #[default]
        On,
        /// Use previous setting.
        Previous,
    }
}

choice! {
    /// FlashFXP "Remote Edit > Default action on save".
    EditOnSave {
        /// Nothing.
        Nothing,
        /// Upload.
        Upload,
        /// Prompt.
        #[default]
        Prompt,
    }
}

choice! {
    /// FlashFXP "Release type" for update checks.
    ReleaseChannel {
        /// Stable.
        #[default]
        Stable,
        /// Beta and Stable.
        Beta,
    }
}

choice! {
    /// FlashFXP "Connections Type" for update checks.
    WebProxy {
        /// Direct.
        Direct,
        /// Automatically detect web proxy settings.
        #[default]
        Auto,
        /// Use the following web proxy settings.
        Custom,
    }
}

choice! {
    /// Horizontal or vertical arrangement.
    Orientation {
        /// Side by side.
        #[default]
        Horizontal,
        /// One above the other.
        Vertical,
    }
}

choice! {
    /// FlashFXP "Position: Queue / Status".
    VerticalPosition {
        /// Top.
        Top,
        /// Bottom.
        #[default]
        Bottom,
    }
}

choice! {
    /// FlashFXP "Position: Transfer Graph".
    GraphPosition {
        /// Bottom.
        #[default]
        Bottom,
        /// Under Status.
        UnderStatus,
        /// Under Queue.
        UnderQueue,
    }
}

choice! {
    /// FlashFXP "Display: List Icons".
    ListStyle {
        /// Large Icons.
        LargeIcons,
        /// Small Icons.
        SmallIcons,
        /// List.
        List,
        /// Details.
        #[default]
        Details,
    }
}

choice! {
    /// FlashFXP "Display: Speed format".
    SpeedFormat {
        /// Auto.
        #[default]
        Auto,
        /// Kilobytes per second (KB/s).
        KilobytesPerSecond,
        /// Kilobits per second (kbps).
        KilobitsPerSecond,
    }
}

choice! {
    /// FlashFXP "Display: Size Format".
    SizeFormat {
        /// Auto.
        #[default]
        Auto,
        /// Kilobytes (KB).
        Kilobytes,
        /// Bytes.
        Bytes,
    }
}

choice! {
    /// A column to sort file lists by.
    SortColumn {
        /// Name.
        #[default]
        Name,
        /// Size.
        Size,
        /// Type or file extension.
        Extension,
        /// Date.
        Date,
        /// Owner (remote lists).
        Owner,
        /// Group (remote lists).
        Group,
        /// Attributes (remote lists).
        Attributes,
    }
}

choice! {
    /// FlashFXP "Graph: Monitor".
    GraphMonitor {
        /// Continuously.
        Continuously,
        /// Only during transfer.
        #[default]
        DuringTransfer,
        /// Only while connected.
        WhileConnected,
    }
}

choice! {
    /// FlashFXP "Graph: Scale Values".
    GraphScale {
        /// None.
        None,
        /// Left.
        #[default]
        Left,
        /// Right.
        Right,
        /// Both.
        Both,
    }
}

choice! {
    /// FlashFXP "Graph: Grid Style".
    GraphGrid {
        /// None.
        None,
        /// Solid.
        Solid,
        /// Dotted.
        #[default]
        Dotted,
    }
}

choice! {
    /// FlashFXP "Graph: Type".
    GraphType {
        /// 3D.
        ThreeD,
        /// Solid.
        #[default]
        Solid,
        /// Line.
        Line,
    }
}

choice! {
    /// The colour theme. A LightFXP setting: FlashFXP has individual colours only.
    ThemeChoice {
        /// Follow the operating system.
        #[default]
        System,
        /// Dark.
        Dark,
        /// Light.
        Light,
    }
}

structured!(ProxyChoice, TimeZone, ListParameters, BufferSize);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_ports() {
        assert_eq!(ConnectionType::Ftp.default_port(), 21);
        assert_eq!(ConnectionType::FtpExplicitTls.default_port(), 21);
        assert_eq!(ConnectionType::FtpImplicit.default_port(), 990);
        assert_eq!(ConnectionType::Sftp.default_port(), 22);
        assert!(!ConnectionType::Ftp.is_encrypted());
        assert_eq!(
            ConnectionType::ALL
                .iter()
                .filter(|kind| kind.is_encrypted())
                .count(),
            4
        );
    }

    #[test]
    fn list_parameters() {
        assert_eq!(ListParameters::Default.flags(), "");
        assert_eq!(ListParameters::ShowHidden.flags(), "-al");
        assert_eq!(
            ListParameters::Custom("-la --time-style=long-iso".to_owned()).flags(),
            "-la --time-style=long-iso"
        );
    }

    #[test]
    fn choices_are_written_in_kebab_case() {
        #[derive(Serialize, Deserialize, PartialEq, Debug)]
        struct Probe {
            connection: ConnectionType,
            list: ListParameters,
            buffer: BufferSize,
            floor: TlsFloor,
        }
        let probe = Probe {
            connection: ConnectionType::FtpExplicitTls,
            list: ListParameters::Custom("-la".to_owned()),
            buffer: BufferSize::Kilobytes(256),
            floor: TlsFloor::Tls12,
        };
        let text = toml::to_string(&probe).unwrap();
        assert!(text.contains("connection = \"ftp-explicit-tls\""), "{text}");
        assert!(text.contains("floor = \"tls12\""), "{text}");
        assert_eq!(toml::from_str::<Probe>(&text).unwrap(), probe);
    }
}
