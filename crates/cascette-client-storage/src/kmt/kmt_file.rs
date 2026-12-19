//! KMT V8 standalone on-disk format parser.
//!
//! The KMT V8 format stores key-to-location mappings in a two-level structure:
//! - A sorted section of 32-byte entries for binary search
//! - An update section of 1024-byte pages (25 entries of 40 bytes each)
//!
//! The file layout:
//! ```text
//! [OuterHeader: 8 bytes]            -- data_length + Jenkins hash
//! [Padding to 16-byte boundary]
//! [InnerHeader: 16 bytes]           -- revision, bucket, field sizes, etag
//! [Sorted entries: N * 32 bytes]
//! [Padding to 4096-byte boundary]
//! [Update pages: M * 1024 bytes]
//! ```

use cascette_crypto::jenkins::{hashlittle, hashlittle2};

use crate::{Result, StorageError};

/// Outer header size in bytes.
pub const KMT_V8_OUTER_HEADER_SIZE: usize = 8;

/// Inner header size in bytes.
pub const KMT_V8_INNER_HEADER_SIZE: usize = 0x10;

/// Sorted entry size in bytes.
pub const KMT_V8_SORTED_ENTRY_SIZE: usize = 32;

/// Update entry size in bytes.
pub const KMT_V8_UPDATE_ENTRY_SIZE: usize = 40;

/// Update page size in bytes.
pub const KMT_V8_UPDATE_PAGE_SIZE: usize = 1024;

/// Maximum entries per update page (1024 / 40 = 25).
pub const KMT_V8_ENTRIES_PER_PAGE: usize = KMT_V8_UPDATE_PAGE_SIZE / KMT_V8_UPDATE_ENTRY_SIZE;

/// Minimum update section size.
pub const KMT_V8_MIN_UPDATE_SIZE: usize = 0x7800;

/// Inner header alignment.
pub const KMT_V8_INNER_ALIGNMENT: usize = 16;

/// Update section alignment.
pub const KMT_V8_UPDATE_ALIGNMENT: usize = 4096;

// ---------------------------------------------------------------------------
// Outer header
// ---------------------------------------------------------------------------

/// Outer header wrapping the inner data with a Jenkins integrity hash.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KmtV8OuterHeader {
    /// Size of the inner data (everything after this header, before update section).
    pub data_length: u32,
    /// Jenkins `hashlittle` hash of the inner data.
    pub hash: u32,
}

impl KmtV8OuterHeader {
    /// Parse from the first 8 bytes of a buffer.
    pub fn parse(data: &[u8]) -> Result<Self> {
        if data.len() < KMT_V8_OUTER_HEADER_SIZE {
            return Err(StorageError::InvalidFormat(
                "KMT V8 outer header: buffer too small".into(),
            ));
        }
        let data_length = u32::from_le_bytes([data[0], data[1], data[2], data[3]]);
        let hash = u32::from_le_bytes([data[4], data[5], data[6], data[7]]);
        Ok(Self { data_length, hash })
    }

    /// Serialize to 8 bytes.
    pub fn to_bytes(&self) -> [u8; KMT_V8_OUTER_HEADER_SIZE] {
        let mut buf = [0u8; KMT_V8_OUTER_HEADER_SIZE];
        buf[0..4].copy_from_slice(&self.data_length.to_le_bytes());
        buf[4..8].copy_from_slice(&self.hash.to_le_bytes());
        buf
    }
}

// ---------------------------------------------------------------------------
// Inner header
// ---------------------------------------------------------------------------

/// Inner header describing the KMT V8 bucket parameters.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KmtV8InnerHeader {
    /// Format revision (must be >= 8).
    pub revision: u16,
    /// Bucket index (0-15).
    pub bucket_index: u8,
    /// Flags (expected 0).
    pub flags: u8,
    /// Key size in bytes (must be 8).
    pub key_size: u8,
    /// Hash size in bytes (must be 8).
    pub hash_size: u8,
    /// Content key size in bytes (must be 0x10).
    pub content_key_size: u8,
    /// Padding byte.
    pub padding: u8,
    /// ETag data for CDN cache validation.
    pub etag_data: u64,
}

impl KmtV8InnerHeader {
    /// Parse from 16 bytes.
    pub fn parse(data: &[u8]) -> Result<Self> {
        if data.len() < KMT_V8_INNER_HEADER_SIZE {
            return Err(StorageError::InvalidFormat(
                "KMT V8 inner header: buffer too small".into(),
            ));
        }
        let revision = u16::from_le_bytes([data[0], data[1]]);
        if revision < 8 {
            return Err(StorageError::InvalidFormat(format!(
                "KMT V8 inner header: revision {revision} < 8"
            )));
        }
        let bucket_index = data[2];
        if bucket_index > 0x0F {
            return Err(StorageError::InvalidFormat(format!(
                "KMT V8 inner header: bucket_index {bucket_index} > 15"
            )));
        }
        let flags = data[3];
        let key_size = data[4];
        if key_size != 8 {
            return Err(StorageError::InvalidFormat(format!(
                "KMT V8 inner header: key_size {key_size} != 8"
            )));
        }
        let hash_size = data[5];
        if hash_size != 8 {
            return Err(StorageError::InvalidFormat(format!(
                "KMT V8 inner header: hash_size {hash_size} != 8"
            )));
        }
        let content_key_size = data[6];
        if content_key_size != 0x10 {
            return Err(StorageError::InvalidFormat(format!(
                "KMT V8 inner header: content_key_size {content_key_size:#x} != 0x10"
            )));
        }
        let padding = data[7];
        let etag_data = u64::from_le_bytes([
            data[8], data[9], data[10], data[11], data[12], data[13], data[14], data[15],
        ]);
        Ok(Self {
            revision,
            bucket_index,
            flags,
            key_size,
            hash_size,
            content_key_size,
            padding,
            etag_data,
        })
    }

    /// Serialize to 16 bytes.
    pub fn to_bytes(&self) -> [u8; KMT_V8_INNER_HEADER_SIZE] {
        let mut buf = [0u8; KMT_V8_INNER_HEADER_SIZE];
        buf[0..2].copy_from_slice(&self.revision.to_le_bytes());
        buf[2] = self.bucket_index;
        buf[3] = self.flags;
        buf[4] = self.key_size;
        buf[5] = self.hash_size;
        buf[6] = self.content_key_size;
        buf[7] = self.padding;
        buf[8..16].copy_from_slice(&self.etag_data.to_le_bytes());
        buf
    }
}

// ---------------------------------------------------------------------------
// Sorted entry (32 bytes)
// ---------------------------------------------------------------------------

/// A sorted section entry mapping an EKey to a storage location.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KmtV8SortedEntry {
    /// Full 16-byte encoding key.
    pub ekey: [u8; 16],
    /// Storage offset stored as two LE u32s (low, high).
    storage_offset_low: u32,
    storage_offset_high: u32,
    /// Encoded (compressed) size.
    pub encoded_size: u32,
    /// Decoded (uncompressed) size.
    pub decoded_size: u32,
}

impl KmtV8SortedEntry {
    /// Create a new sorted entry.
    pub fn new(ekey: [u8; 16], storage_offset: u64, encoded_size: u32, decoded_size: u32) -> Self {
        Self {
            ekey,
            storage_offset_low: storage_offset as u32,
            storage_offset_high: (storage_offset >> 32) as u32,
            encoded_size,
            decoded_size,
        }
    }

    /// Combined 64-bit storage offset.
    pub fn storage_offset(&self) -> u64 {
        u64::from(self.storage_offset_high) << 32 | u64::from(self.storage_offset_low)
    }

    /// Parse from 32 bytes.
    pub fn parse(data: &[u8]) -> Result<Self> {
        if data.len() < KMT_V8_SORTED_ENTRY_SIZE {
            return Err(StorageError::InvalidFormat(
                "KMT V8 sorted entry: buffer too small".into(),
            ));
        }
        let mut ekey = [0u8; 16];
        ekey.copy_from_slice(&data[0..16]);
        let storage_offset_low = u32::from_le_bytes([data[16], data[17], data[18], data[19]]);
        let storage_offset_high = u32::from_le_bytes([data[20], data[21], data[22], data[23]]);
        let encoded_size = u32::from_le_bytes([data[24], data[25], data[26], data[27]]);
        let decoded_size = u32::from_le_bytes([data[28], data[29], data[30], data[31]]);
        Ok(Self {
            ekey,
            storage_offset_low,
            storage_offset_high,
            encoded_size,
            decoded_size,
        })
    }

    /// Serialize to 32 bytes.
    pub fn to_bytes(&self) -> [u8; KMT_V8_SORTED_ENTRY_SIZE] {
        let mut buf = [0u8; KMT_V8_SORTED_ENTRY_SIZE];
        buf[0..16].copy_from_slice(&self.ekey);
        buf[16..20].copy_from_slice(&self.storage_offset_low.to_le_bytes());
        buf[20..24].copy_from_slice(&self.storage_offset_high.to_le_bytes());
        buf[24..28].copy_from_slice(&self.encoded_size.to_le_bytes());
        buf[28..32].copy_from_slice(&self.decoded_size.to_le_bytes());
        buf
    }
}

// ---------------------------------------------------------------------------
// Update entry (40 bytes)
// ---------------------------------------------------------------------------

/// An update section entry with a Jenkins hash guard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KmtV8UpdateEntry {
    /// Jenkins hash guard: `hashlittle2(entry[4..37], pc=0, pb=0).pc | 0x80000000`.
    pub hash_guard: u32,
    /// Full 16-byte encoding key.
    pub ekey: [u8; 16],
    /// Storage offset stored as two LE u32s (low, high).
    storage_offset_low: u32,
    storage_offset_high: u32,
    /// Encoded (compressed) size.
    pub encoded_size: u32,
    /// Decoded (uncompressed) size.
    pub decoded_size: u32,
    /// Entry status (1-7).
    pub status: u8,
    /// Padding bytes.
    pub padding: [u8; 3],
}

impl KmtV8UpdateEntry {
    /// Create a new update entry, computing the hash guard automatically.
    pub fn new(
        ekey: [u8; 16],
        storage_offset: u64,
        encoded_size: u32,
        decoded_size: u32,
        status: u8,
    ) -> Self {
        let mut entry = Self {
            hash_guard: 0,
            ekey,
            storage_offset_low: storage_offset as u32,
            storage_offset_high: (storage_offset >> 32) as u32,
            encoded_size,
            decoded_size,
            status,
            padding: [0; 3],
        };
        let bytes = entry.to_bytes();
        entry.hash_guard = Self::compute_hash_guard(&bytes);
        entry
    }

    /// Combined 64-bit storage offset.
    pub fn storage_offset(&self) -> u64 {
        u64::from(self.storage_offset_high) << 32 | u64::from(self.storage_offset_low)
    }

    /// Compute the hash guard for a serialized 40-byte entry.
    ///
    /// Hashes bytes [4..37] with `hashlittle2(pc=0, pb=0)` and returns `pc | 0x80000000`.
    pub fn compute_hash_guard(entry_bytes: &[u8; KMT_V8_UPDATE_ENTRY_SIZE]) -> u32 {
        let mut pc: u32 = 0;
        let mut pb: u32 = 0;
        hashlittle2(&entry_bytes[4..37], &mut pc, &mut pb);
        pc | 0x8000_0000
    }

    /// Check if the hash guard matches the entry contents.
    pub fn validate_hash_guard(&self) -> bool {
        let bytes = self.to_bytes();
        self.hash_guard == Self::compute_hash_guard(&bytes)
    }

    /// Parse from 40 bytes.
    pub fn parse(data: &[u8]) -> Result<Self> {
        if data.len() < KMT_V8_UPDATE_ENTRY_SIZE {
            return Err(StorageError::InvalidFormat(
                "KMT V8 update entry: buffer too small".into(),
            ));
        }
        let hash_guard = u32::from_le_bytes([data[0], data[1], data[2], data[3]]);
        let mut ekey = [0u8; 16];
        ekey.copy_from_slice(&data[4..20]);
        let storage_offset_low = u32::from_le_bytes([data[20], data[21], data[22], data[23]]);
        let storage_offset_high = u32::from_le_bytes([data[24], data[25], data[26], data[27]]);
        let encoded_size = u32::from_le_bytes([data[28], data[29], data[30], data[31]]);
        let decoded_size = u32::from_le_bytes([data[32], data[33], data[34], data[35]]);
        let status = data[36];
        let mut padding = [0u8; 3];
        padding.copy_from_slice(&data[37..40]);
        Ok(Self {
            hash_guard,
            ekey,
            storage_offset_low,
            storage_offset_high,
            encoded_size,
            decoded_size,
            status,
            padding,
        })
    }

    /// Serialize to 40 bytes.
    pub fn to_bytes(&self) -> [u8; KMT_V8_UPDATE_ENTRY_SIZE] {
        let mut buf = [0u8; KMT_V8_UPDATE_ENTRY_SIZE];
        buf[0..4].copy_from_slice(&self.hash_guard.to_le_bytes());
        buf[4..20].copy_from_slice(&self.ekey);
        buf[20..24].copy_from_slice(&self.storage_offset_low.to_le_bytes());
        buf[24..28].copy_from_slice(&self.storage_offset_high.to_le_bytes());
        buf[28..32].copy_from_slice(&self.encoded_size.to_le_bytes());
        buf[32..36].copy_from_slice(&self.decoded_size.to_le_bytes());
        buf[36] = self.status;
        buf[37..40].copy_from_slice(&self.padding);
        buf
    }

    /// Check if the entry slot is occupied (high bit set in hash_guard).
    pub fn is_valid(&self) -> bool {
        self.hash_guard & 0x8000_0000 != 0
    }
}

// ---------------------------------------------------------------------------
// Update page (1024 bytes)
// ---------------------------------------------------------------------------

/// A fixed-size page of update entries.
#[derive(Debug, Clone)]
pub struct KmtV8UpdatePage {
    entries: Vec<KmtV8UpdateEntry>,
}

impl KmtV8UpdatePage {
    /// Create an empty page.
    pub fn new() -> Self {
        Self {
            entries: Vec::new(),
        }
    }

    /// Number of entries.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Check if the page is empty.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Get entries.
    pub fn entries(&self) -> &[KmtV8UpdateEntry] {
        &self.entries
    }

    /// Add an entry. Returns false if the page is full.
    pub fn push(&mut self, entry: KmtV8UpdateEntry) -> bool {
        if self.entries.len() >= KMT_V8_ENTRIES_PER_PAGE {
            return false;
        }
        self.entries.push(entry);
        true
    }

    /// Parse from a 1024-byte buffer. Returns `Ok(None)` for empty pages.
    ///
    /// Every occupied update slot is validated against its hash guard.
    pub fn from_bytes(data: &[u8]) -> Result<Option<Self>> {
        if data.len() < KMT_V8_UPDATE_PAGE_SIZE {
            return Ok(None);
        }
        // First 4 bytes zero means empty page
        if data[0..4] == [0, 0, 0, 0] {
            return Ok(None);
        }

        let mut entries = Vec::new();
        let mut offset = 0;
        while offset + KMT_V8_UPDATE_ENTRY_SIZE <= KMT_V8_UPDATE_PAGE_SIZE
            && entries.len() < KMT_V8_ENTRIES_PER_PAGE
        {
            let hash_guard = u32::from_le_bytes([
                data[offset],
                data[offset + 1],
                data[offset + 2],
                data[offset + 3],
            ]);
            if hash_guard == 0 {
                break;
            }
            let entry = KmtV8UpdateEntry::parse(&data[offset..offset + KMT_V8_UPDATE_ENTRY_SIZE])?;
            if !entry.validate_hash_guard() {
                return Err(StorageError::InvalidFormat(format!(
                    "KMT V8 update entry hash guard mismatch at page offset {offset}"
                )));
            }
            entries.push(entry);
            offset += KMT_V8_UPDATE_ENTRY_SIZE;
        }

        if entries.is_empty() {
            Ok(None)
        } else {
            Ok(Some(Self { entries }))
        }
    }

    /// Serialize to 1024 bytes.
    pub fn to_bytes(&self) -> [u8; KMT_V8_UPDATE_PAGE_SIZE] {
        let mut buf = [0u8; KMT_V8_UPDATE_PAGE_SIZE];
        for (i, entry) in self.entries.iter().enumerate() {
            let start = i * KMT_V8_UPDATE_ENTRY_SIZE;
            buf[start..start + KMT_V8_UPDATE_ENTRY_SIZE].copy_from_slice(&entry.to_bytes());
        }
        buf
    }
}

impl Default for KmtV8UpdatePage {
    fn default() -> Self {
        Self::new()
    }
}

// ---------------------------------------------------------------------------
// KMT V8 file
// ---------------------------------------------------------------------------

/// Parsed KMT V8 file.
#[derive(Debug, Clone)]
pub struct KmtV8File {
    /// Outer header (data length + integrity hash).
    pub outer_header: KmtV8OuterHeader,
    /// Inner header (format parameters).
    pub inner_header: KmtV8InnerHeader,
    /// Sorted entries (binary-searchable by ekey).
    pub sorted_entries: Vec<KmtV8SortedEntry>,
    /// Update pages (append-only log, newest last).
    pub update_pages: Vec<KmtV8UpdatePage>,
}

impl KmtV8File {
    /// Parse a KMT V8 file from raw bytes.
    ///
    /// Follows the Agent.exe validation pipeline: outer header hash,
    /// inner header fields, guarded sorted section hash, and update
    /// section hash guards (minimum 0x7800-byte update area).
    pub fn parse(data: &[u8]) -> Result<Self> {
        if data.len() < KMT_V8_OUTER_HEADER_SIZE {
            return Err(StorageError::InvalidFormat(
                "KMT V8: file too small for outer header".into(),
            ));
        }

        let outer_header = KmtV8OuterHeader::parse(data)?;
        let header_length = outer_header.data_length as usize;
        if header_length < KMT_V8_INNER_HEADER_SIZE {
            return Err(StorageError::InvalidFormat(format!(
                "KMT V8: unsupported header length {header_length} (need at least {KMT_V8_INNER_HEADER_SIZE})"
            )));
        }
        let header_end = KMT_V8_OUTER_HEADER_SIZE
            .checked_add(header_length)
            .ok_or_else(|| StorageError::InvalidFormat("KMT V8: header length overflow".into()))?;
        if header_end > data.len() {
            return Err(StorageError::InvalidFormat(format!(
                "KMT V8: header extends past EOF ({header_end} > {})",
                data.len()
            )));
        }

        // Outer hash covers bytes [8, 8 + data_length).
        let header_region = &data[KMT_V8_OUTER_HEADER_SIZE..header_end];
        let mut pc: u32 = 0;
        let mut pb: u32 = 0;
        hashlittle2(header_region, &mut pc, &mut pb);
        if pc != outer_header.hash {
            return Err(StorageError::InvalidFormat(format!(
                "KMT V8: hash mismatch (computed {pc:#010x}, expected {:#010x})",
                outer_header.hash
            )));
        }

        let inner_header = KmtV8InnerHeader::parse(&header_region[..KMT_V8_INNER_HEADER_SIZE])?;
        if inner_header.flags != 0 {
            tracing::warn!(
                "KMT V8: unknown flags 0x{:02x}, ignoring",
                inner_header.flags
            );
        }

        // Guarded sorted section, aligned to 16 bytes from file start.
        let sorted_offset = align_up(header_end, 16);
        if sorted_offset + 8 > data.len() {
            return Err(StorageError::InvalidFormat(
                "KMT V8: truncated sorted section header".into(),
            ));
        }
        let entry_byte_count = u32::from_le_bytes(
            data[sorted_offset..sorted_offset + 4]
                .try_into()
                .unwrap_or([0; 4]),
        ) as usize;
        let stored_hash = u32::from_le_bytes(
            data[sorted_offset + 4..sorted_offset + 8]
                .try_into()
                .unwrap_or([0; 4]),
        );
        let sorted_data_start = sorted_offset + 8;
        if entry_byte_count > data.len() - sorted_data_start {
            return Err(StorageError::InvalidFormat(
                "KMT V8: truncated sorted section entries".into(),
            ));
        }
        let sorted_data = &data[sorted_data_start..sorted_data_start + entry_byte_count];
        let sorted_count = entry_byte_count / KMT_V8_SORTED_ENTRY_SIZE;

        // Validate rolling Jenkins hash over 32-byte entries (alternate
        // iterative hashlittle is accepted for compatibility).
        let mut hash: u32 = 0;
        let mut hash2: u32 = 0;
        for i in 0..sorted_count {
            let offset = i * KMT_V8_SORTED_ENTRY_SIZE;
            hashlittle2(
                &sorted_data[offset..offset + KMT_V8_SORTED_ENTRY_SIZE],
                &mut hash,
                &mut hash2,
            );
        }
        let mut alt_hash: u32 = 0;
        for i in 0..sorted_count {
            let offset = i * KMT_V8_SORTED_ENTRY_SIZE;
            alt_hash = hashlittle(
                &sorted_data[offset..offset + KMT_V8_SORTED_ENTRY_SIZE],
                alt_hash,
            );
        }
        if hash != stored_hash && alt_hash != stored_hash {
            return Err(StorageError::InvalidFormat(format!(
                "KMT V8: invalid sorted hash (computed {hash:#010x}, expected {stored_hash:#010x})"
            )));
        }

        let mut sorted_entries = Vec::with_capacity(sorted_count);
        for i in 0..sorted_count {
            let offset = i * KMT_V8_SORTED_ENTRY_SIZE;
            sorted_entries.push(KmtV8SortedEntry::parse(
                &sorted_data[offset..offset + KMT_V8_SORTED_ENTRY_SIZE],
            )?);
        }

        let update_start = align_up(sorted_data_start + entry_byte_count, 4096);
        if update_start >= data.len() {
            return Err(StorageError::InvalidFormat(
                "KMT V8: truncated update section".into(),
            ));
        }
        let available = data.len() - update_start;
        if available < KMT_V8_MIN_UPDATE_SIZE {
            return Err(StorageError::InvalidFormat(format!(
                "KMT V8: truncated update section ({available} bytes, need {KMT_V8_MIN_UPDATE_SIZE})"
            )));
        }
        let page_count = available / KMT_V8_UPDATE_PAGE_SIZE;
        let mut update_pages = Vec::new();
        for page_index in 0..page_count {
            let offset = update_start + page_index * KMT_V8_UPDATE_PAGE_SIZE;
            if let Some(page) = KmtV8UpdatePage::from_bytes(&data[offset..])? {
                update_pages.push(page);
            }
        }

        Ok(Self {
            outer_header,
            inner_header,
            sorted_entries,
            update_pages,
        })
    }

    /// Parse and validate a KMT V8 file for a specific bucket index.
    pub fn parse_for_bucket(data: &[u8], bucket_index: u8) -> Result<Self> {
        let file = Self::parse(data)?;
        if file.inner_header.bucket_index != bucket_index {
            return Err(StorageError::InvalidFormat(format!(
                "KMT V8: bucket mismatch (header {}, expected {bucket_index})",
                file.inner_header.bucket_index
            )));
        }
        Ok(file)
    }

    /// Serialize the file to bytes with correct alignment.
    pub fn to_bytes(&self) -> Vec<u8> {
        let inner_header_bytes = self.inner_header.to_bytes();
        let header_length = inner_header_bytes.len();
        let mut pc: u32 = 0;
        let mut pb: u32 = 0;
        hashlittle2(&inner_header_bytes, &mut pc, &mut pb);
        let outer_header = KmtV8OuterHeader {
            data_length: header_length as u32,
            hash: pc,
        };

        let inner_end = KMT_V8_OUTER_HEADER_SIZE + header_length;
        let sorted_offset = align_up(inner_end, 16);

        let mut sorted_entries_bytes =
            Vec::with_capacity(self.sorted_entries.len() * KMT_V8_SORTED_ENTRY_SIZE);
        for entry in &self.sorted_entries {
            sorted_entries_bytes.extend_from_slice(&entry.to_bytes());
        }
        let mut sorted_hash: u32 = 0;
        let mut sorted_hash2: u32 = 0;
        for entry in &self.sorted_entries {
            hashlittle2(&entry.to_bytes(), &mut sorted_hash, &mut sorted_hash2);
        }
        let mut sorted_section = Vec::with_capacity(8 + sorted_entries_bytes.len());
        sorted_section.extend_from_slice(&(sorted_entries_bytes.len() as u32).to_le_bytes());
        sorted_section.extend_from_slice(&sorted_hash.to_le_bytes());
        sorted_section.extend_from_slice(&sorted_entries_bytes);

        let update_offset = align_up(sorted_offset + sorted_section.len(), 4096);
        let update_data_size = self.update_pages.len() * KMT_V8_UPDATE_PAGE_SIZE;
        let total_update_size = update_data_size.max(KMT_V8_MIN_UPDATE_SIZE);
        let total_size = update_offset + total_update_size;

        let mut out = vec![0u8; total_size];
        out[..KMT_V8_OUTER_HEADER_SIZE].copy_from_slice(&outer_header.to_bytes());
        out[KMT_V8_OUTER_HEADER_SIZE..inner_end].copy_from_slice(&inner_header_bytes);
        out[sorted_offset..sorted_offset + sorted_section.len()].copy_from_slice(&sorted_section);
        for (i, page) in self.update_pages.iter().enumerate() {
            let page_offset = update_offset + i * KMT_V8_UPDATE_PAGE_SIZE;
            out[page_offset..page_offset + KMT_V8_UPDATE_PAGE_SIZE]
                .copy_from_slice(&page.to_bytes());
        }

        out
    }

    /// Lookup an entry by ekey.
    ///
    /// Searches update pages newest-first (linear scan), then falls back to
    /// binary search in the sorted section.
    pub fn lookup(&self, ekey: &[u8; 16]) -> Option<KmtV8SortedEntry> {
        // Check update pages newest first
        for page in self.update_pages.iter().rev() {
            for entry in page.entries() {
                if entry.ekey == *ekey {
                    return Some(KmtV8SortedEntry::new(
                        entry.ekey,
                        entry.storage_offset(),
                        entry.encoded_size,
                        entry.decoded_size,
                    ));
                }
            }
        }

        // Binary search in sorted entries
        self.sorted_entries
            .binary_search_by(|e| e.ekey.cmp(ekey))
            .ok()
            .map(|idx| self.sorted_entries[idx])
    }

    /// Total number of entries (sorted + update).
    pub fn entry_count(&self) -> usize {
        let update_count: usize = self.update_pages.iter().map(KmtV8UpdatePage::len).sum();
        self.sorted_entries.len() + update_count
    }
}

/// Align `value` up to the next multiple of `alignment`.
fn align_up(value: usize, alignment: usize) -> usize {
    (value + alignment - 1) & !(alignment - 1)
}

#[cfg(test)]
#[allow(clippy::expect_used)]
mod tests {
    use super::*;

    fn make_inner_header() -> KmtV8InnerHeader {
        KmtV8InnerHeader {
            revision: 8,
            bucket_index: 0,
            flags: 0,
            key_size: 8,
            hash_size: 8,
            content_key_size: 0x10,
            padding: 0,
            etag_data: 0x1234_5678_9ABC_DEF0,
        }
    }

    fn make_sorted_entry(seed: u8) -> KmtV8SortedEntry {
        KmtV8SortedEntry::new([seed; 16], 0x0001_0000_0000 | u64::from(seed), 1024, 2048)
    }

    #[test]
    fn test_kmt_v8_outer_header_parse() {
        let header = KmtV8OuterHeader {
            data_length: 42,
            hash: 0xDEAD_BEEF,
        };
        let bytes = header.to_bytes();
        let parsed = KmtV8OuterHeader::parse(&bytes).expect("parse");
        assert_eq!(parsed, header);
    }

    #[test]
    fn test_kmt_v8_inner_header_validation() {
        let good = make_inner_header();
        let bytes = good.to_bytes();
        assert!(KmtV8InnerHeader::parse(&bytes).is_ok());

        // Reject revision < 8
        let mut bad = bytes;
        bad[0] = 7;
        bad[1] = 0;
        assert!(KmtV8InnerHeader::parse(&bad).is_err());

        // Reject wrong key_size
        let mut bad = bytes;
        bad[4] = 9;
        assert!(KmtV8InnerHeader::parse(&bad).is_err());

        // Reject wrong hash_size
        let mut bad = bytes;
        bad[5] = 4;
        assert!(KmtV8InnerHeader::parse(&bad).is_err());

        // Reject wrong content_key_size
        let mut bad = bytes;
        bad[6] = 0x08;
        assert!(KmtV8InnerHeader::parse(&bad).is_err());
    }

    #[test]
    fn test_kmt_v8_sorted_entry_roundtrip() {
        let entry = KmtV8SortedEntry::new([0xAA; 16], 0x0001_0000_CAFE, 4096, 8192);
        assert_eq!(entry.storage_offset(), 0x0001_0000_CAFE);

        let bytes = entry.to_bytes();
        let parsed = KmtV8SortedEntry::parse(&bytes).expect("parse");
        assert_eq!(parsed, entry);
        assert_eq!(parsed.storage_offset(), 0x0001_0000_CAFE);
    }

    #[test]
    fn test_kmt_v8_update_entry_hash_guard() {
        let entry = KmtV8UpdateEntry::new([0x11; 16], 0x1000, 512, 1024, 1);
        // Hash guard must have high bit set
        assert!(entry.hash_guard & 0x8000_0000 != 0);
        // Must validate
        assert!(entry.validate_hash_guard());

        // Different key produces different guard
        let entry2 = KmtV8UpdateEntry::new([0x22; 16], 0x1000, 512, 1024, 1);
        assert_ne!(
            entry.hash_guard & 0x7FFF_FFFF,
            entry2.hash_guard & 0x7FFF_FFFF
        );

        // Verify against manual computation
        let bytes = entry.to_bytes();
        let mut pc: u32 = 0;
        let mut pb: u32 = 0;
        hashlittle2(&bytes[4..37], &mut pc, &mut pb);
        assert_eq!(entry.hash_guard, pc | 0x8000_0000);
    }

    #[test]
    fn test_kmt_v8_file_roundtrip() {
        let inner_header = make_inner_header();
        let sorted_entries = vec![
            make_sorted_entry(0x10),
            make_sorted_entry(0x20),
            make_sorted_entry(0x30),
        ];
        let mut page = KmtV8UpdatePage::new();
        page.push(KmtV8UpdateEntry::new([0x40; 16], 0x2000, 256, 512, 2));

        let file = KmtV8File {
            outer_header: KmtV8OuterHeader {
                data_length: 0,
                hash: 0,
            },
            inner_header,
            sorted_entries,
            update_pages: vec![page],
        };

        let bytes = file.to_bytes();
        let parsed = KmtV8File::parse(&bytes).expect("roundtrip parse");

        assert_eq!(parsed.inner_header, file.inner_header);
        assert_eq!(parsed.sorted_entries.len(), 3);
        assert_eq!(parsed.update_pages.len(), 1);
        assert_eq!(parsed.update_pages[0].len(), 1);
        assert_eq!(parsed.update_pages[0].entries()[0].ekey, [0x40; 16]);
    }

    #[test]
    fn test_kmt_v8_lookup_sorted() {
        let inner_header = make_inner_header();
        // Sorted entries must be in ekey order
        let sorted_entries = vec![
            make_sorted_entry(0x10),
            make_sorted_entry(0x20),
            make_sorted_entry(0x30),
        ];

        let file = KmtV8File {
            outer_header: KmtV8OuterHeader {
                data_length: 0,
                hash: 0,
            },
            inner_header,
            sorted_entries,
            update_pages: vec![],
        };

        let bytes = file.to_bytes();
        let file = KmtV8File::parse(&bytes).expect("parse");

        // Found
        let result = file.lookup(&[0x20; 16]);
        assert!(result.is_some());
        let entry = result.expect("found");
        assert_eq!(entry.ekey, [0x20; 16]);
        assert_eq!(entry.encoded_size, 1024);

        // Not found
        assert!(file.lookup(&[0xFF; 16]).is_none());
    }

    #[test]
    fn test_kmt_v8_lookup_update_wins() {
        let inner_header = make_inner_header();
        let sorted_entries = vec![make_sorted_entry(0x20)];

        // Update page has same ekey with different sizes
        let mut page = KmtV8UpdatePage::new();
        page.push(KmtV8UpdateEntry::new([0x20; 16], 0x9000, 9999, 8888, 1));

        let file = KmtV8File {
            outer_header: KmtV8OuterHeader {
                data_length: 0,
                hash: 0,
            },
            inner_header,
            sorted_entries,
            update_pages: vec![page],
        };

        let bytes = file.to_bytes();
        let file = KmtV8File::parse(&bytes).expect("parse");

        let result = file.lookup(&[0x20; 16]).expect("found");
        // Update entry should win over sorted entry
        assert_eq!(result.encoded_size, 9999);
        assert_eq!(result.decoded_size, 8888);
        assert_eq!(result.storage_offset(), 0x9000);
    }

    #[test]
    fn test_kmt_v8_alignment() {
        let inner_header = make_inner_header();
        let sorted_entries = vec![make_sorted_entry(0x10)];
        let mut page = KmtV8UpdatePage::new();
        page.push(KmtV8UpdateEntry::new([0x50; 16], 0x3000, 100, 200, 1));

        let file = KmtV8File {
            outer_header: KmtV8OuterHeader {
                data_length: 0,
                hash: 0,
            },
            inner_header,
            sorted_entries,
            update_pages: vec![page],
        };

        let bytes = file.to_bytes();

        // Outer header is 8 bytes; inner header follows immediately.
        let inner_start = KMT_V8_OUTER_HEADER_SIZE;
        let outer = KmtV8OuterHeader::parse(&bytes).expect("outer");
        let header_end = inner_start + outer.data_length as usize;

        // Sorted section starts at a 16-byte boundary from file start.
        let sorted_offset = align_up(header_end, 16);
        assert_eq!(sorted_offset % KMT_V8_INNER_ALIGNMENT, 0);
        let entry_count = u32::from_le_bytes(
            bytes[sorted_offset..sorted_offset + 4]
                .try_into()
                .expect("count bytes"),
        ) as usize;
        let sorted_size = entry_count + 8;

        // Update section starts at 4096-byte boundary.
        let update_start = align_up(sorted_offset + sorted_size, KMT_V8_UPDATE_ALIGNMENT);
        assert_eq!(update_start % KMT_V8_UPDATE_ALIGNMENT, 0);

        // Verify update data is at that offset
        assert!(update_start + KMT_V8_UPDATE_PAGE_SIZE <= bytes.len());
        let page = KmtV8UpdatePage::from_bytes(&bytes[update_start..])
            .expect("update page parse should succeed")
            .expect("update page should be present");
        assert_eq!(page.entries()[0].ekey, [0x50; 16]);
    }

    #[test]
    fn test_kmt_v8_empty_file_roundtrip() {
        let inner_header = make_inner_header();
        let file = KmtV8File {
            outer_header: KmtV8OuterHeader {
                data_length: 0,
                hash: 0,
            },
            inner_header,
            sorted_entries: vec![],
            update_pages: vec![],
        };

        let bytes = file.to_bytes();
        let parsed = KmtV8File::parse(&bytes).expect("empty file should parse");

        assert_eq!(parsed.sorted_entries.len(), 0);
        assert_eq!(parsed.update_pages.len(), 0);
        assert_eq!(parsed.inner_header, file.inner_header);
        // The update area is padded to the documented minimum size.
        assert!(bytes.len() >= KMT_V8_MIN_UPDATE_SIZE);
    }

    #[test]
    fn test_kmt_v8_parse_for_bucket_rejects_mismatch() {
        let mut inner_header = make_inner_header();
        inner_header.bucket_index = 3;
        let file = KmtV8File {
            outer_header: KmtV8OuterHeader {
                data_length: 0,
                hash: 0,
            },
            inner_header,
            sorted_entries: vec![make_sorted_entry(0x10)],
            update_pages: vec![],
        };

        let bytes = file.to_bytes();
        assert!(
            KmtV8File::parse_for_bucket(&bytes, 3).is_ok(),
            "matching bucket should parse"
        );
        assert!(
            KmtV8File::parse_for_bucket(&bytes, 4).is_err(),
            "mismatched bucket must be rejected"
        );
    }
}
