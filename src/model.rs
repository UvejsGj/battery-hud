use std::time::Instant;

/// A battery reading. `percent` is None when the level is unknown.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Level {
    pub percent: Option<u8>,
    pub charging: bool,
}

impl Level {
    pub const UNKNOWN: Level = Level { percent: None, charging: false };
}

#[derive(Clone, Debug, PartialEq)]
pub struct MouseStatus {
    pub level: Level,
    /// What the mouse calls itself, or None when it does not say.
    pub name: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PodsStatus {
    pub left: Level,
    pub right: Level,
    pub case: Level,
    pub at: Instant,
}
