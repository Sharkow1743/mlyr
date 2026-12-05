use std::fmt;
use std::ops::Deref;

use crate::validation::ValidationError;

pub const DEFAULT_VOICE_ID: &str = "default";
pub const MAX_VOICE_ID_LEN: usize = 64;

#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct VoiceId(String);

impl VoiceId {
    pub fn new(id: impl Into<String>) -> Result<Self, ValidationError> {
        let trimmed = id.into().trim().to_string();
        if trimmed.is_empty() {
            return Err(ValidationError::EmptyVoiceId);
        }
        if trimmed.len() > MAX_VOICE_ID_LEN
            || !trimmed
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
        {
            return Err(ValidationError::InvalidVoiceId { id: trimmed });
        }
        Ok(Self(trimmed))
    }

    pub fn default_id() -> Self {
        Self(DEFAULT_VOICE_ID.to_string())
    }

    pub fn v1() -> Self {
        Self("v1".to_string())
    }

    pub fn v2() -> Self {
        Self("v2".to_string())
    }

    pub fn v3() -> Self {
        Self("v3".to_string())
    }

    pub fn is_default(&self) -> bool {
        self.0 == DEFAULT_VOICE_ID
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl Default for VoiceId {
    fn default() -> Self {
        Self::default_id()
    }
}

impl AsRef<str> for VoiceId {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

impl Deref for VoiceId {
    type Target = str;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl fmt::Display for VoiceId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl TryFrom<&str> for VoiceId {
    type Error = ValidationError;

    fn try_from(value: &str) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

impl TryFrom<String> for VoiceId {
    type Error = ValidationError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum VoiceRole {
    Primary,
    Secondary,
    Tertiary,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum AgentKind {
    #[default]
    Person,
    Character,
    Group,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Singer {
    pub name: String,
    pub kind: AgentKind,
}

impl Singer {
    pub fn new(name: impl Into<String>, kind: AgentKind) -> Self {
        Self {
            name: name.into().trim().to_string(),
            kind,
        }
    }

    pub fn person(name: impl Into<String>) -> Self {
        Self::new(name, AgentKind::Person)
    }

    pub fn character(name: impl Into<String>) -> Self {
        Self::new(name, AgentKind::Character)
    }

    pub fn group(name: impl Into<String>) -> Self {
        Self::new(name, AgentKind::Group)
    }
}

impl From<&str> for Singer {
    fn from(value: &str) -> Self {
        Self::person(value)
    }
}

impl From<String> for Singer {
    fn from(value: String) -> Self {
        Self::person(value)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Voice {
    pub id: VoiceId,
    pub role: VoiceRole,
    pub kind: AgentKind,
    pub singers: Vec<Singer>,
}

impl Voice {
    pub fn new(id: VoiceId, role: VoiceRole) -> Self {
        Self {
            id,
            role,
            kind: AgentKind::Person,
            singers: Vec::new(),
        }
    }

    pub fn with_kind(id: VoiceId, role: VoiceRole, kind: AgentKind) -> Self {
        Self {
            id,
            role,
            kind,
            singers: Vec::new(),
        }
    }

    pub fn primary(
        id: impl TryInto<VoiceId, Error = ValidationError>,
    ) -> Result<Self, ValidationError> {
        Ok(Self::new(id.try_into()?, VoiceRole::Primary))
    }

    pub fn secondary(
        id: impl TryInto<VoiceId, Error = ValidationError>,
    ) -> Result<Self, ValidationError> {
        Ok(Self::new(id.try_into()?, VoiceRole::Secondary))
    }

    pub fn tertiary(
        id: impl TryInto<VoiceId, Error = ValidationError>,
    ) -> Result<Self, ValidationError> {
        Ok(Self::new(id.try_into()?, VoiceRole::Tertiary))
    }

    pub fn kind(mut self, kind: AgentKind) -> Self {
        self.kind = kind;
        self
    }

    pub fn with_singer(mut self, singer: impl Into<Singer>) -> Self {
        let singer = singer.into();
        if !singer.name.is_empty() {
            self.singers.push(singer);
        }
        self
    }

    pub fn with_singer_kind(self, name: impl Into<String>, kind: AgentKind) -> Self {
        self.with_singer(Singer::new(name, kind))
    }
}
