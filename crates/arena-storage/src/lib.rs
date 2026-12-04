use arena_domain::{AppSettings, ChatSession, UserDataExport};
use directories::ProjectDirs;
use std::fs;
use std::path::{Path, PathBuf};
use thiserror::Error;

const SERVICE_NAME: &str = "org.foss.arena-unofficially";
const KEY_USER: &str = "arena_api_key";

#[derive(Debug, Error)]
pub enum StorageError {
    #[error("Impossibile determinare la directory dati dell'applicazione")]
    NoDataDir,
    #[error("Errore I/O locale: {0}")]
    Io(#[from] std::io::Error),
    #[error("Errore formato dati: {0}")]
    Json(#[from] serde_json::Error),
    #[error("Errore archivio credenziali di sistema")]
    Keyring,
}

#[derive(Debug, Clone)]
pub struct LocalStore {
    root_dir: PathBuf,
}

impl LocalStore {
    pub fn default_os() -> Result<Self, StorageError> {
        let proj = ProjectDirs::from("org", "foss", "arena-unofficially")
            .ok_or(StorageError::NoDataDir)?;
        let root_dir = proj.data_local_dir().to_path_buf();
        fs::create_dir_all(&root_dir)?;
        Ok(Self { root_dir })
    }

    pub fn with_dir(root_dir: impl AsRef<Path>) -> Result<Self, StorageError> {
        let root_dir = root_dir.as_ref().to_path_buf();
        fs::create_dir_all(&root_dir)?;
        Ok(Self { root_dir })
    }

    fn data_file(&self) -> PathBuf {
        self.root_dir.join("user_data.json")
    }

    pub fn load_all(&self) -> Result<UserDataExport, StorageError> {
        let path = self.data_file();
        if !path.exists() {
            return Ok(UserDataExport::default());
        }
        let raw = fs::read_to_string(path)?;
        Ok(serde_json::from_str(&raw)?)
    }

    pub fn save_all(
        &self,
        settings: &AppSettings,
        favorites: &[String],
        sessions: &[ChatSession],
    ) -> Result<(), StorageError> {
        let payload = UserDataExport::new(settings.clone(), favorites.to_vec(), sessions.to_vec());
        let raw = serde_json::to_string_pretty(&payload)?;
        fs::write(self.data_file(), raw)?;
        Ok(())
    }

    pub fn wipe_all(&self) -> Result<(), StorageError> {
        let path = self.data_file();
        if path.exists() {
            fs::remove_file(path)?;
        }
        let _ = delete_api_key();
        Ok(())
    }
}

pub fn save_api_key(api_key: &str) -> Result<(), StorageError> {
    let entry = keyring::Entry::new(SERVICE_NAME, KEY_USER).map_err(|_| StorageError::Keyring)?;
    entry
        .set_password(api_key.trim())
        .map_err(|_| StorageError::Keyring)
}

pub fn load_api_key() -> Result<Option<String>, StorageError> {
    let entry = keyring::Entry::new(SERVICE_NAME, KEY_USER).map_err(|_| StorageError::Keyring)?;
    match entry.get_password() {
        Ok(pw) if !pw.trim().is_empty() => Ok(Some(pw)),
        Ok(_) => Ok(None),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(_) => Err(StorageError::Keyring),
    }
}

pub fn delete_api_key() -> Result<(), StorageError> {
    let entry = keyring::Entry::new(SERVICE_NAME, KEY_USER).map_err(|_| StorageError::Keyring)?;
    match entry.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(_) => Err(StorageError::Keyring),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn save_load_and_wipe_local_data() {
        let dir = tempdir().unwrap();
        let store = LocalStore::with_dir(dir.path()).unwrap();
        let settings = AppSettings::default();
        let favs = vec!["coding-router-preview".to_string()];
        let sessions = vec![ChatSession::new("Test", "coding-router-preview")];

        store.save_all(&settings, &favs, &sessions).unwrap();
        let loaded = store.load_all().unwrap();
        assert_eq!(loaded.favorites, favs);
        assert_eq!(loaded.sessions.len(), 1);

        store.wipe_all().unwrap();
        let after_wipe = store.load_all().unwrap();
        assert!(after_wipe.sessions.is_empty());
    }
}
