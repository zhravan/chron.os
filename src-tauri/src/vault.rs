use keyring::Entry;
use uuid::Uuid;

const SERVICE_NAME: &str = "app.chronos.desktop";

/// Credential references are opaque identifiers persisted in SQLite.
/// Secret material is only read from or written to the OS credential store.
pub trait CredentialVault: Send + Sync {
    fn store(&self, credential_ref: &str, secret: &str) -> Result<(), String>;
    fn retrieve(&self, credential_ref: &str) -> Result<String, String>;
    fn delete(&self, credential_ref: &str) -> Result<(), String>;
}

#[derive(Default)]
pub struct OsCredentialVault;

impl OsCredentialVault {
    fn entry(credential_ref: &str) -> Result<Entry, String> {
        Entry::new(SERVICE_NAME, credential_ref)
            .map_err(|_| "OS credential store is unavailable or inaccessible".to_string())
    }

    pub fn new_reference() -> String {
        Uuid::new_v4().to_string()
    }
}

impl CredentialVault for OsCredentialVault {
    fn store(&self, credential_ref: &str, secret: &str) -> Result<(), String> {
        if credential_ref.is_empty() || secret.is_empty() {
            return Err("Credential reference and secret are required".to_string());
        }
        Self::entry(credential_ref)?
            .set_password(secret)
            .map_err(|_| "Could not write to the OS credential store".to_string())
    }

    fn retrieve(&self, credential_ref: &str) -> Result<String, String> {
        Self::entry(credential_ref)?
            .get_password()
            .map_err(|error| match error {
                keyring::Error::NoEntry => "Credential was not found in the OS credential store".to_string(),
                _ => "Could not read from the OS credential store".to_string(),
            })
    }

    fn delete(&self, credential_ref: &str) -> Result<(), String> {
        match Self::entry(credential_ref)?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(_) => Err("Could not delete from the OS credential store".to_string()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::CredentialVault;
    use std::{collections::HashMap, sync::Mutex};

    #[derive(Default)]
    struct MemoryVault(Mutex<HashMap<String, String>>);

    impl CredentialVault for MemoryVault {
        fn store(&self, reference: &str, secret: &str) -> Result<(), String> {
            self.0.lock().unwrap().insert(reference.into(), secret.into());
            Ok(())
        }

        fn retrieve(&self, reference: &str) -> Result<String, String> {
            self.0.lock().unwrap().get(reference).cloned()
                .ok_or_else(|| "missing".into())
        }

        fn delete(&self, reference: &str) -> Result<(), String> {
            self.0.lock().unwrap().remove(reference);
            Ok(())
        }
    }

    #[test]
    fn vault_contract_stores_reads_and_deletes_secrets() {
        let vault = MemoryVault::default();
        vault.store("opaque-ref", "secret-value").unwrap();
        assert_eq!(vault.retrieve("opaque-ref").unwrap(), "secret-value");
        vault.delete("opaque-ref").unwrap();
        assert!(vault.retrieve("opaque-ref").is_err());
    }
}
