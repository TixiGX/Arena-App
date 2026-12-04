use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use thiserror::Error;
use uuid::Uuid;

#[derive(Debug, Error)]
pub enum DomainError {
    #[error("Il prompt non può essere vuoto")]
    EmptyPrompt,
    #[error("Il prompt supera la lunghezza massima consentita ({max} caratteri)")]
    PromptTooLong { max: usize },
    #[error("ID modello non valido")]
    InvalidModelId,
    #[error("Errore di serializzazione: {0}")]
    Serialization(#[from] serde_json::Error),
}

pub const MAX_PROMPT_CHARS: usize = 32_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Language {
    #[default]
    It,
    En,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ThemeMode {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AppSettings {
    pub language: Language,
    pub theme: ThemeMode,
    pub text_scale: f32,
    pub reduced_motion: bool,
    pub high_contrast: bool,
    pub telemetry_enabled: bool,
    pub data_sharing_notice_accepted: bool,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            language: Language::It,
            theme: ThemeMode::System,
            text_scale: 1.0,
            reduced_motion: false,
            high_contrast: false,
            // Telemetria disattivata per impostazione predefinita
            telemetry_enabled: false,
            data_sharing_notice_accepted: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    System,
    User,
    Assistant,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ChatMessage {
    pub id: Uuid,
    pub role: Role,
    pub content: String,
    pub created_at: DateTime<Utc>,
}

impl ChatMessage {
    pub fn new(role: Role, content: impl Into<String>) -> Self {
        Self {
            id: Uuid::new_v4(),
            role,
            content: content.into(),
            created_at: Utc::now(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ChatSession {
    pub id: Uuid,
    pub title: String,
    pub model_id: String,
    pub messages: Vec<ChatMessage>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl ChatSession {
    pub fn new(title: impl Into<String>, model_id: impl Into<String>) -> Self {
        let now = Utc::now();
        Self {
            id: Uuid::new_v4(),
            title: title.into(),
            model_id: model_id.into(),
            messages: Vec::new(),
            created_at: now,
            updated_at: now,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ModelInfo {
    pub id: String,
    pub owned_by: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct UserDataExport {
    pub version: u32,
    pub exported_at: DateTime<Utc>,
    pub settings: AppSettings,
    pub favorites: Vec<String>,
    pub sessions: Vec<ChatSession>,
}

impl UserDataExport {
    pub fn new(settings: AppSettings, favorites: Vec<String>, sessions: Vec<ChatSession>) -> Self {
        Self {
            version: 1,
            exported_at: Utc::now(),
            settings,
            favorites,
            sessions,
        }
    }

    pub fn to_json_pretty(&self) -> Result<String, DomainError> {
        Ok(serde_json::to_string_pretty(self)?)
    }

    pub fn from_json(raw: &str) -> Result<Self, DomainError> {
        Ok(serde_json::from_str(raw)?)
    }
}

pub fn validate_prompt(input: &str) -> Result<String, DomainError> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err(DomainError::EmptyPrompt);
    }
    let count = trimmed.chars().count();
    if count > MAX_PROMPT_CHARS {
        return Err(DomainError::PromptTooLong {
            max: MAX_PROMPT_CHARS,
        });
    }
    Ok(trimmed.to_string())
}

pub fn validate_model_id(model_id: &str) -> Result<String, DomainError> {
    let trimmed = model_id.trim();
    if trimmed.is_empty() || trimmed.contains(char::is_whitespace) {
        return Err(DomainError::InvalidModelId);
    }
    Ok(trimmed.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_settings_disable_telemetry() {
        let s = AppSettings::default();
        assert!(!s.telemetry_enabled);
        assert!(!s.data_sharing_notice_accepted);
    }

    #[test]
    fn prompt_validation_rejects_empty_and_oversized() {
        assert!(matches!(validate_prompt("   "), Err(DomainError::EmptyPrompt)));
        let long = "a".repeat(MAX_PROMPT_CHARS + 1);
        assert!(matches!(
            validate_prompt(&long),
            Err(DomainError::PromptTooLong { .. })
        ));
        assert_eq!(validate_prompt("  ciao  ").unwrap(), "ciao");
    }

    #[test]
    fn export_import_roundtrip() {
        let mut session = ChatSession::new("Test", "coding-router-preview");
        session.messages.push(ChatMessage::new(Role::User, "Ciao"));
        let export = UserDataExport::new(
            AppSettings::default(),
            vec!["coding-router-preview".into()],
            vec![session],
        );
        let json = export.to_json_pretty().unwrap();
        let parsed = UserDataExport::from_json(&json).unwrap();
        assert_eq!(export.favorites, parsed.favorites);
        assert_eq!(export.sessions.len(), 1);
    }
}
