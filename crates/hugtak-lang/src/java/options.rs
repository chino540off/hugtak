/// Java language release selected for parsing.
///
/// Every numbered release from Java 8 through Java 25 is accepted. The parser
/// may support only a subset of a selected release; this setting provides the
/// version boundary for syntax added in subsequent parser milestones.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct JavaSourceLevel(u8);

impl JavaSourceLevel {
    pub const JAVA_8: Self = Self(8);
    pub const JAVA_11: Self = Self(11);
    pub const JAVA_17: Self = Self(17);
    pub const JAVA_21: Self = Self(21);
    pub const JAVA_22: Self = Self(22);
    pub const JAVA_23: Self = Self(23);
    pub const JAVA_24: Self = Self(24);
    pub const JAVA_25: Self = Self(25);

    /// Create a source level for a supported Java release.
    ///
    /// Returns None for releases older than Java 8 or newer than Java 25.
    pub const fn new(release: u8) -> Option<Self> {
        if release >= 8 && release <= 25 {
            Some(Self(release))
        } else {
            None
        }
    }

    /// Return the Java release number.
    pub const fn release(self) -> u8 {
        self.0
    }
}

impl Default for JavaSourceLevel {
    fn default() -> Self {
        Self::JAVA_25
    }
}

/// Configuration applied by the Java parser.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct JavaParserOptions {
    /// Java language release to target.
    pub source_level: JavaSourceLevel,
    /// Whether preview syntax for the selected release may be parsed.
    ///
    /// Preview syntax remains unsupported until its grammar is implemented.
    /// Keeping this separate from source_level prevents preview features
    /// from being enabled implicitly by selecting a recent Java release.
    pub enable_preview_features: bool,
}

impl Default for JavaParserOptions {
    fn default() -> Self {
        Self {
            source_level: JavaSourceLevel::default(),
            enable_preview_features: false,
        }
    }
}
