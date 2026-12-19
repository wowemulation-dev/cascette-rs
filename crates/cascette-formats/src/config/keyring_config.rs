//! Keyring Config file format implementation
//!
//! Keyring Config files contain encryption keys for decrypting protected CASC content.
//! Each entry maps an 8-byte key ID to a 16-byte encryption key used for Salsa20
//! decryption of BLTE encrypted blocks.
//!
//! Keyring config hashes are referenced in the Ribbit versions response `KeyRing` column,
//! not in build configs. The config is fetched from CDN using the standard config path.

use std::io::{BufRead, BufReader, Read, Write};

use super::is_valid_key;

/// Keyring Configuration containing encryption key entries
///
/// Format: `key-{KEY_ID_HEX} = {KEY_VALUE_HEX}` per line. Key IDs are
/// 4-16 bytes (8-32 hex chars) and key values are 1-16 bytes (2-32 hex
/// chars).
#[derive(Debug, Clone)]
pub struct KeyringConfig {
    /// Ordered list of keyring entries
    entries: Vec<KeyringEntry>,
}

/// A single encryption key entry from the keyring
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyringEntry {
    /// Key identifier as 8-32 lowercase hex characters (4-16 bytes)
    pub key_id: String,
    /// Encryption key as 2-32 lowercase hex characters (1-16 bytes)
    pub key_value: String,
}

/// Key ID prefix in config files
const KEY_PREFIX: &str = "key-";

/// Validate a non-empty even-length hex string within the byte range.
fn is_valid_short_hex(value: &str, min_bytes: usize, max_bytes: usize) -> bool {
    let len = value.len();
    len >= min_bytes * 2
        && len <= max_bytes * 2
        && len.is_multiple_of(2)
        && value.chars().all(|c| c.is_ascii_hexdigit())
}

impl KeyringConfig {
    /// Create a new empty `KeyringConfig`
    pub fn new() -> Self {
        Self {
            entries: Vec::new(),
        }
    }

    /// Parse `KeyringConfig` from a reader
    pub fn parse<R: Read>(reader: R) -> Result<Self, Box<dyn std::error::Error>> {
        let mut entries = Vec::new();
        let reader = BufReader::new(reader);

        for line in reader.lines() {
            let line = line?;
            let line = line.trim();

            // Skip empty lines and comments
            if line.is_empty() || line.starts_with('#') {
                continue;
            }

            // Agent.exe accepts both `key-<hex> = <hex>` and
            // `key-<hex>=<hex>` forms; trim optional whitespace around '='.
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            let key = key.trim();
            let value = value.trim();
            if !is_valid_key(key) {
                continue;
            }
            let Some(key_id) = key.strip_prefix(KEY_PREFIX) else {
                continue;
            };

            // Normalize to lowercase for consistent lookups
            let key_id = key_id.to_ascii_lowercase();
            let key_value = value.to_ascii_lowercase();

            entries.push(KeyringEntry { key_id, key_value });
        }

        Ok(Self { entries })
    }

    /// Build the config file content
    pub fn build(&self) -> Vec<u8> {
        let mut output = Vec::new();

        for entry in &self.entries {
            let _ = writeln!(
                output,
                "{}{} = {}",
                KEY_PREFIX, entry.key_id, entry.key_value
            );
        }

        output
    }

    /// Validate the keyring configuration
    pub fn validate(&self) -> Result<(), ValidationError> {
        let mut seen: std::collections::HashMap<&str, &str> = std::collections::HashMap::new();

        for (i, entry) in self.entries.iter().enumerate() {
            // Key ID must be 8-32 hex chars (4-16 bytes, even length)
            if entry.key_id.len() < 8
                || entry.key_id.len() > 32
                || !entry.key_id.len().is_multiple_of(2)
            {
                return Err(ValidationError::IdLength {
                    index: i,
                    actual: entry.key_id.len(),
                });
            }
            if !entry.key_id.chars().all(|c| c.is_ascii_hexdigit()) {
                return Err(ValidationError::IdFormat {
                    index: i,
                    value: entry.key_id.clone(),
                });
            }

            // Key value must be 2-32 hex chars (1-16 bytes, even length)
            if !is_valid_short_hex(&entry.key_value, 1, 16) {
                return Err(ValidationError::KeyValue {
                    index: i,
                    key_id: entry.key_id.clone(),
                });
            }

            match seen.get(entry.key_id.as_str()) {
                Some(&existing) if existing != entry.key_value.as_str() => {
                    return Err(ValidationError::DuplicateKeyId {
                        index: i,
                        key_id: entry.key_id.clone(),
                    });
                }
                Some(_) => {}
                None => {
                    seen.insert(entry.key_id.as_str(), entry.key_value.as_str());
                }
            }
        }

        Ok(())
    }

    /// Get all entries
    pub fn entries(&self) -> &[KeyringEntry] {
        &self.entries
    }

    /// Number of key entries
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether the keyring is empty
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Look up a key by its 16-char hex key ID
    ///
    /// Returns the 32-char hex key value if found. The lookup is case-insensitive.
    pub fn get_key(&self, key_id: &str) -> Option<&str> {
        let key_id_lower = key_id.to_ascii_lowercase();
        self.entries
            .iter()
            .find(|e| e.key_id == key_id_lower)
            .map(|e| e.key_value.as_str())
    }

    /// Look up a key by its numeric u64 key ID
    ///
    /// Returns the hex key value if found. Matches both 16-char (8-byte)
    /// IDs and shorter key IDs whose numeric value equals `id`.
    pub fn get_key_by_id(&self, id: u64) -> Option<&str> {
        let hex_id = format!("{id:016x}");
        if let Some(value) = self.get_key(&hex_id) {
            return Some(value);
        }
        self.entries
            .iter()
            .find(|e| e.key_id.len() <= 16 && u64::from_str_radix(&e.key_id, 16).ok() == Some(id))
            .map(|e| e.key_value.as_str())
    }

    /// Add a key entry
    ///
    /// Both key_id and key_value are normalized to lowercase.
    pub fn add_entry(&mut self, key_id: impl Into<String>, key_value: impl Into<String>) {
        self.entries.push(KeyringEntry {
            key_id: key_id.into().to_ascii_lowercase(),
            key_value: key_value.into().to_ascii_lowercase(),
        });
    }
}

impl Default for KeyringConfig {
    fn default() -> Self {
        Self::new()
    }
}

/// Keyring config validation errors
#[derive(Debug, thiserror::Error)]
pub enum ValidationError {
    /// Key ID has wrong length (expected 8-32 hex chars, 4-16 bytes)
    #[error("entry {index}: key ID must be 8-32 hex chars (4-16 bytes), got {actual} hex chars")]
    IdLength { index: usize, actual: usize },
    /// Key ID contains non-hex characters
    #[error("entry {index}: key ID is not valid hex: {value}")]
    IdFormat { index: usize, value: String },
    /// Key value is not a valid 2-32 char hex string (1-16 bytes)
    #[error("entry {index} (key {key_id}): key value must be 2-32 hex chars (1-16 bytes)")]
    KeyValue { index: usize, key_id: String },
    /// Duplicate key ID with a different key value
    #[error("entry {index}: duplicate key ID {key_id} with a different key value")]
    DuplicateKeyId { index: usize, key_id: String },
}

impl crate::CascFormat for KeyringConfig {
    fn parse(data: &[u8]) -> Result<Self, Box<dyn std::error::Error>> {
        Self::parse(data)
    }

    fn build(&self) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
        Ok(self.build())
    }
}

#[cfg(test)]
#[allow(clippy::expect_used, clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_single_entry() {
        let data = b"key-4eb4869f95f23b53 = c9316739348dcc033aa8112f9a3acf5d\n";
        let config = KeyringConfig::parse(&data[..]).unwrap();

        assert_eq!(config.len(), 1);
        assert_eq!(config.entries()[0].key_id, "4eb4869f95f23b53");
        assert_eq!(
            config.entries()[0].key_value,
            "c9316739348dcc033aa8112f9a3acf5d"
        );
    }

    #[test]
    fn test_parse_without_spaces_around_equals() {
        let data = b"key-4eb4869f95f23b53=c9316739348dcc033aa8112f9a3acf5d\n";
        let config = KeyringConfig::parse(&data[..]).unwrap();
        assert_eq!(config.len(), 1);
        assert_eq!(config.entries()[0].key_id, "4eb4869f95f23b53");
        assert_eq!(
            config.entries()[0].key_value,
            "c9316739348dcc033aa8112f9a3acf5d"
        );
    }

    #[test]
    fn test_parse_multiple_entries() {
        let data = b"key-1b3e4e1ecfb25877 = 3de60d37c664723595f27c5cdbf08bfa\n\
                      key-205901f51aabb942 = c68778823c964c6f247acc0f4a2584f8\n";
        let config = KeyringConfig::parse(&data[..]).unwrap();

        assert_eq!(config.len(), 2);
        assert_eq!(config.entries()[0].key_id, "1b3e4e1ecfb25877");
        assert_eq!(config.entries()[1].key_id, "205901f51aabb942");
    }

    #[test]
    fn test_parse_skips_comments_and_empty() {
        let data = b"# Keyring Config\n\
                      \n\
                      key-4eb4869f95f23b53 = c9316739348dcc033aa8112f9a3acf5d\n\
                      \n";
        let config = KeyringConfig::parse(&data[..]).unwrap();

        assert_eq!(config.len(), 1);
    }

    #[test]
    fn test_parse_skips_non_key_lines() {
        let data = b"key-4eb4869f95f23b53 = c9316739348dcc033aa8112f9a3acf5d\n\
                      other-field = some_value\n";
        let config = KeyringConfig::parse(&data[..]).unwrap();

        assert_eq!(config.len(), 1);
    }

    #[test]
    fn test_parse_normalizes_case() {
        let data = b"key-4EB4869F95F23B53 = C9316739348DCC033AA8112F9A3ACF5D\n";
        let config = KeyringConfig::parse(&data[..]).unwrap();

        assert_eq!(config.entries()[0].key_id, "4eb4869f95f23b53");
        assert_eq!(
            config.entries()[0].key_value,
            "c9316739348dcc033aa8112f9a3acf5d"
        );
    }

    #[test]
    fn test_get_key() {
        let data = b"key-4eb4869f95f23b53 = c9316739348dcc033aa8112f9a3acf5d\n";
        let config = KeyringConfig::parse(&data[..]).unwrap();

        assert_eq!(
            config.get_key("4eb4869f95f23b53"),
            Some("c9316739348dcc033aa8112f9a3acf5d")
        );
        // Case-insensitive
        assert_eq!(
            config.get_key("4EB4869F95F23B53"),
            Some("c9316739348dcc033aa8112f9a3acf5d")
        );
        assert!(config.get_key("0000000000000000").is_none());
    }

    #[test]
    fn test_get_key_by_id() {
        let data = b"key-4eb4869f95f23b53 = c9316739348dcc033aa8112f9a3acf5d\n";
        let config = KeyringConfig::parse(&data[..]).unwrap();

        assert_eq!(
            config.get_key_by_id(0x4eb4869f95f23b53),
            Some("c9316739348dcc033aa8112f9a3acf5d")
        );
        assert!(config.get_key_by_id(0).is_none());
    }

    #[test]
    fn test_validate_valid() {
        let mut config = KeyringConfig::new();
        config.add_entry("4eb4869f95f23b53", "c9316739348dcc033aa8112f9a3acf5d");

        assert!(config.validate().is_ok());
    }

    #[test]
    fn test_validate_empty() {
        let config = KeyringConfig::new();
        assert!(config.validate().is_ok());
    }

    #[test]
    fn test_validate_bad_key_id_length() {
        let mut config = KeyringConfig::new();
        config.add_entry("short", "c9316739348dcc033aa8112f9a3acf5d");

        let err = config.validate().unwrap_err();
        assert!(err.to_string().contains("8-32 hex chars"));
    }

    #[test]
    fn test_validate_bad_key_value() {
        let mut config = KeyringConfig::new();
        config.add_entry("4eb4869f95f23b53", "tooshort");

        let err = config.validate().unwrap_err();
        assert!(err.to_string().contains("2-32 hex chars"));
    }

    #[test]
    fn test_validate_accepts_variable_lengths() {
        let mut config = KeyringConfig::new();
        // 4-byte ID (8 hex), 8-byte value (16 hex)
        config.add_entry("aabbccdd", "0123456789abcdef");
        // 16-byte ID (32 hex), 1-byte value (2 hex)
        config.add_entry("00112233445566778899aabbccddeeff", "ab");
        assert!(config.validate().is_ok());
    }

    #[test]
    fn test_validate_rejects_duplicate_different_value() {
        let mut config = KeyringConfig::new();
        config.add_entry("4eb4869f95f23b53", "c9316739348dcc033aa8112f9a3acf5d");
        config.add_entry("4eb4869f95f23b53", "00000000000000000000000000000000");
        let err = config.validate().unwrap_err();
        assert!(err.to_string().contains("duplicate key ID"));
    }

    #[test]
    fn test_validate_allows_duplicate_same_value() {
        let mut config = KeyringConfig::new();
        config.add_entry("4eb4869f95f23b53", "c9316739348dcc033aa8112f9a3acf5d");
        config.add_entry("4eb4869f95f23b53", "c9316739348dcc033aa8112f9a3acf5d");
        assert!(config.validate().is_ok());
    }

    #[test]
    fn test_round_trip() {
        let mut config = KeyringConfig::new();
        config.add_entry("4eb4869f95f23b53", "c9316739348dcc033aa8112f9a3acf5d");
        config.add_entry("1b3e4e1ecfb25877", "3de60d37c664723595f27c5cdbf08bfa");

        let built = config.build();
        let reparsed = KeyringConfig::parse(&built[..]).unwrap();

        assert_eq!(reparsed.len(), 2);
        assert_eq!(reparsed.entries()[0].key_id, "4eb4869f95f23b53");
        assert_eq!(reparsed.entries()[1].key_id, "1b3e4e1ecfb25877");
        assert_eq!(
            reparsed.entries()[0].key_value,
            "c9316739348dcc033aa8112f9a3acf5d"
        );
    }

    #[test]
    fn test_add_entry_normalizes() {
        let mut config = KeyringConfig::new();
        config.add_entry("4EB4869F95F23B53", "C9316739348DCC033AA8112F9A3ACF5D");

        assert_eq!(config.entries()[0].key_id, "4eb4869f95f23b53");
        assert_eq!(
            config.entries()[0].key_value,
            "c9316739348dcc033aa8112f9a3acf5d"
        );
    }

    #[test]
    fn test_is_empty() {
        let config = KeyringConfig::new();
        assert_eq!(config.len(), 0);

        let mut config2 = KeyringConfig::new();
        config2.add_entry("4eb4869f95f23b53", "c9316739348dcc033aa8112f9a3acf5d");
        assert_ne!(config2.len(), 0);
    }
}
