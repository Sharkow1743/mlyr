use crate::ValidationError;

#[derive(Debug, PartialEq, Eq, Clone)]
pub struct Source {
    pub kind: String,
    pub name: Option<String>,
    pub content: Option<String>,
}

impl Source {
    pub fn new(kind: impl Into<String>, name: String, content: String) -> Self {
        Self {
            kind: kind.into(),
            name: Some(name),
            content: Some(content),
        }
    }

    pub fn with_name_or_content(
        kind: impl Into<String>,
        name: Option<String>,
        content: Option<String>,
    ) -> Result<Self, ValidationError> {
        let is_name_present = if let Some(name_str) = &name
            && !name_str.is_empty()
        {
            true
        } else {
            false
        };

        let is_content_present = if let Some(content_str) = &content
            && !content_str.is_empty()
        {
            true
        } else {
            false
        };

        if !is_name_present && !is_content_present {
            Err(ValidationError::EmptySourceAttribution)
        } else {
            Ok(Self {
                kind: kind.into(),
                name,
                content,
            })
        }
    }

    pub fn with_name(kind: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            kind: kind.into(),
            name: Some(name.into()),
            content: None,
        }
    }

    pub fn with_content(kind: impl Into<String>, content: impl Into<String>) -> Self {
        Self {
            kind: kind.into(),
            name: None,
            content: Some(content.into()),
        }
    }
}
