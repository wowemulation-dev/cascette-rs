use crate::blte::BlteFile;
use crate::encoding::{
    ESpecTable, EncodingError, EncodingHeader,
    entry::{CKeyPageEntry, EKeyPageEntry},
    index::IndexEntry,
};
use binrw::{BinRead, BinWrite};
use cascette_crypto::{ContentKey, EncodingKey};
use std::io::{Cursor, Read};

/// Page data with entries
#[derive(Debug, Clone)]
pub struct Page<T> {
    /// List of entries in this page
    pub entries: Vec<T>,
    /// Original binary page data (preserved for exact reconstruction)
    pub original_data: Vec<u8>,
}

/// Complete encoding file structure
#[derive(Debug, Clone)]
pub struct EncodingFile {
    /// File header with metadata
    pub header: EncodingHeader,
    /// `ESpec` compression specification table (comes after header)
    pub espec_table: ESpecTable,
    /// Content key index for page lookups
    pub ckey_index: Vec<IndexEntry>,
    /// Content key pages
    pub ckey_pages: Vec<Page<CKeyPageEntry>>,
    /// Encoding key index for page lookups
    pub ekey_index: Vec<IndexEntry>,
    /// Encoding key pages
    pub ekey_pages: Vec<Page<EKeyPageEntry>>,
    /// Self-describing `ESpec` at end of file
    pub trailing_espec: Option<String>,
}

impl EncodingFile {
    /// Parse `CKey` pages from cursor
    fn parse_ckey_pages(
        cursor: &mut Cursor<&[u8]>,
        header: &EncodingHeader,
        ckey_index: &[IndexEntry],
    ) -> Result<Vec<Page<CKeyPageEntry>>, EncodingError> {
        let mut ckey_pages = Vec::with_capacity(header.ckey_page_count as usize);
        let ckey_page_size = header.ckey_page_size();
        let ckey_hash_size = header.ckey_hash_size;
        let ekey_hash_size = header.ekey_hash_size;

        // Minimum entry size: 1 (key_count) + 5 (file_size) + ckey_hash_size
        let min_entry_size = 1 + 5 + ckey_hash_size as u64;

        for index in ckey_index {
            let mut page_data = vec![0u8; ckey_page_size];
            cursor.read_exact(&mut page_data)?;

            // Verify checksum
            if !index.verify(&page_data) {
                return Err(EncodingError::ChecksumMismatch);
            }

            // Parse entries from page using BinRead
            let mut page_cursor = Cursor::new(&page_data);
            let mut entries = Vec::new();

            while page_cursor.position() < page_data.len() as u64 {
                let pos_before = page_cursor.position();
                // Try to read entry using BinRead implementation
                match CKeyPageEntry::read_options(
                    &mut page_cursor,
                    binrw::Endian::Big,
                    (ckey_hash_size, ekey_hash_size),
                ) {
                    Ok(entry) => {
                        entries.push(entry);
                    }
                    Err(e) => {
                        // Check if we're at the end of meaningful data
                        let remaining = page_data.len() as u64 - pos_before;
                        if remaining < min_entry_size {
                            break; // Not enough space for another entry
                        }
                        // If we have space but still failed, it might be padding
                        // Check the next byte to see if it's zero (padding)
                        page_cursor.set_position(pos_before);
                        if let Ok(next_byte) =
                            u8::read_options(&mut page_cursor, binrw::Endian::Big, ())
                            && next_byte == 0x00
                        {
                            break; // Hit padding
                        }
                        // Reset and break on any other error
                        page_cursor.set_position(pos_before);
                        return Err(EncodingError::BinRw(e));
                    }
                }
            }

            ckey_pages.push(Page {
                entries,
                original_data: page_data,
            });
        }

        Ok(ckey_pages)
    }

    /// Parse `EKey` pages from cursor
    fn parse_ekey_pages(
        cursor: &mut Cursor<&[u8]>,
        header: &EncodingHeader,
        ekey_index: &[IndexEntry],
    ) -> Result<Vec<Page<EKeyPageEntry>>, EncodingError> {
        let mut ekey_pages = Vec::with_capacity(header.ekey_page_count as usize);
        let ekey_page_size = header.ekey_page_size();
        let ekey_hash_size = header.ekey_hash_size;

        // Minimum entry size: ekey_hash_size + 4 (espec_index) + 5 (file_size)
        let min_entry_size = ekey_hash_size as u64 + 4 + 5;

        for index in ekey_index {
            let mut page_data = vec![0u8; ekey_page_size];
            cursor.read_exact(&mut page_data)?;

            // Verify checksum
            if !index.verify(&page_data) {
                return Err(EncodingError::ChecksumMismatch);
            }

            // Parse entries from page using BinRead
            let mut page_cursor = Cursor::new(&page_data);
            let mut entries = Vec::new();

            while page_cursor.position() < page_data.len() as u64 {
                let pos_before = page_cursor.position();
                // Try to read entry using BinRead implementation
                match EKeyPageEntry::read_options(
                    &mut page_cursor,
                    binrw::Endian::Big,
                    (ekey_hash_size,),
                ) {
                    Ok(entry) => {
                        entries.push(entry);
                    }
                    Err(e) => {
                        // Check if we're at the end of meaningful data
                        let remaining = page_data.len() as u64 - pos_before;
                        if remaining < min_entry_size {
                            break; // Not enough space for another entry
                        }
                        // If we have space but still failed, it might be padding
                        // Check for both sentinel patterns:
                        // 1. espec_index == 0xFFFFFFFF (padding sentinel)
                        // 2. all-zero key + espec_index == 0 (zero-fill padding)
                        page_cursor.set_position(pos_before);
                        let check_size = ekey_hash_size as usize + 4;
                        let mut check_bytes = vec![0u8; check_size];
                        if page_cursor.read_exact(&mut check_bytes).is_ok() {
                            let espec_start = ekey_hash_size as usize;
                            let espec_bytes: [u8; 4] = check_bytes[espec_start..espec_start + 4]
                                .try_into()
                                .unwrap_or([0; 4]);
                            let espec_val = u32::from_be_bytes(espec_bytes);
                            let key_all_zero = check_bytes[..ekey_hash_size as usize]
                                .iter()
                                .all(|&b| b == 0x00);
                            if espec_val == 0xFFFF_FFFF || (espec_val == 0 && key_all_zero) {
                                break; // Hit padding
                            }
                        }
                        // Reset and break on any other error
                        page_cursor.set_position(pos_before);
                        return Err(EncodingError::BinRw(e));
                    }
                }
            }

            ekey_pages.push(Page {
                entries,
                original_data: page_data,
            });
        }

        Ok(ekey_pages)
    }
    /// Parse encoding file from BLTE-compressed data
    pub fn parse_blte(data: &[u8]) -> Result<Self, EncodingError> {
        // First decompress BLTE
        let mut cursor = Cursor::new(data);
        let blte = BlteFile::read_options(&mut cursor, binrw::Endian::Big, ())?;
        let decompressed = blte.decompress()?;

        // Parse decompressed encoding data
        Self::parse(&decompressed)
    }

    /// Parse encoding file from decompressed data
    pub fn parse(data: &[u8]) -> Result<Self, EncodingError> {
        let mut cursor = Cursor::new(data);

        // Read header
        let header =
            EncodingHeader::read_options(&mut cursor, binrw::Endian::Big, ()).map_err(|e| {
                if let binrw::Error::AssertFail { message, .. } = &e
                    && message.contains("Invalid encoding magic")
                {
                    // Extract the actual magic bytes for better error
                    let magic = [data[0], data[1]];
                    return EncodingError::InvalidMagic(magic);
                }
                EncodingError::BinRw(e)
            })?;

        // Validate header
        header.validate()?;

        // Read ESpec table (comes right after header per CASC specification)
        let mut espec_data = vec![0u8; header.espec_block_size as usize];
        cursor.read_exact(&mut espec_data)?;
        let espec_table = ESpecTable::parse(&espec_data)?;

        // Read CKey index (first key uses ckey_hash_size bytes)
        let mut ckey_index = Vec::with_capacity(header.ckey_page_count as usize);
        let ckey_key_size = header.ckey_hash_size as usize;

        for _ in 0..header.ckey_page_count {
            let mut first_key = [0u8; 16];
            let mut checksum = [0u8; 16];
            cursor.read_exact(&mut first_key[..ckey_key_size])?;
            cursor.read_exact(&mut checksum)?;
            ckey_index.push(IndexEntry::new(first_key, checksum));
        }

        // Read CKey pages
        let ckey_pages = Self::parse_ckey_pages(&mut cursor, &header, &ckey_index)?;

        // Read EKey index (first key uses ekey_hash_size bytes)
        let mut ekey_index = Vec::with_capacity(header.ekey_page_count as usize);
        let ekey_key_size = header.ekey_hash_size as usize;
        for _ in 0..header.ekey_page_count {
            let mut first_key = [0u8; 16];
            let mut checksum = [0u8; 16];
            cursor.read_exact(&mut first_key[..ekey_key_size])?;
            cursor.read_exact(&mut checksum)?;
            ekey_index.push(IndexEntry::new(first_key, checksum));
        }

        // Read EKey pages
        let ekey_pages = Self::parse_ekey_pages(&mut cursor, &header, &ekey_index)?;

        // Read trailing self-describing ESpec if present
        let mut trailing_data = Vec::new();
        cursor.read_to_end(&mut trailing_data)?;
        let trailing_espec = if trailing_data.is_empty() {
            None
        } else {
            Some(String::from_utf8_lossy(&trailing_data).to_string())
        };

        Ok(Self {
            header,
            espec_table,
            ckey_index,
            ckey_pages,
            ekey_index,
            ekey_pages,
            trailing_espec,
        })
    }

    /// Build encoding file into raw bytes
    pub fn build(&self) -> Result<Vec<u8>, EncodingError> {
        let mut data = Vec::new();
        let mut cursor = Cursor::new(&mut data);

        // Write header
        self.header
            .write_options(&mut cursor, binrw::Endian::Big, ())?;

        // Write ESpec table (right after header per CASC specification)
        let espec_data = self.espec_table.build();
        if espec_data.len() != self.header.espec_block_size as usize {
            return Err(EncodingError::InvalidESpecSize);
        }
        std::io::Write::write_all(&mut cursor, &espec_data)?;

        // Use original CKey page data (exact binary preservation)
        let mut ckey_pages_data = Vec::new();
        let mut ckey_index_updated = Vec::new();

        for (page_idx, page) in self.ckey_pages.iter().enumerate() {
            // Use the original page data exactly as it was
            let page_data = page.original_data.clone();

            // Calculate checksum of original data (should match original index)
            let checksum = md5::compute(&page_data);
            let original_index = &self.ckey_index[page_idx];

            // Use the original index entry (should be identical)
            ckey_index_updated.push(IndexEntry::new(original_index.first_key, *checksum));
            ckey_pages_data.push(page_data);
        }

        // Write updated CKey index (truncate first key to header key size)
        let ckey_key_size = self.header.ckey_hash_size as usize;
        for entry in &ckey_index_updated {
            std::io::Write::write_all(&mut cursor, &entry.first_key[..ckey_key_size])?;
            std::io::Write::write_all(&mut cursor, &entry.checksum)?;
        }

        // Write CKey pages
        for page_data in &ckey_pages_data {
            std::io::Write::write_all(&mut cursor, page_data)?;
        }

        // Use original EKey page data (exact binary preservation)
        let mut ekey_pages_data = Vec::new();
        let mut ekey_index_updated = Vec::new();

        for (page_idx, page) in self.ekey_pages.iter().enumerate() {
            // Use the original page data exactly as it was
            let page_data = page.original_data.clone();

            // Calculate checksum of original data (should match original index)
            let checksum = md5::compute(&page_data);
            let original_index = &self.ekey_index[page_idx];

            // Use the original index entry (should be identical)
            ekey_index_updated.push(IndexEntry::new(original_index.first_key, *checksum));
            ekey_pages_data.push(page_data);
        }

        // Write updated EKey index (truncate first key to header key size)
        let ekey_key_size = self.header.ekey_hash_size as usize;
        for entry in &ekey_index_updated {
            std::io::Write::write_all(&mut cursor, &entry.first_key[..ekey_key_size])?;
            std::io::Write::write_all(&mut cursor, &entry.checksum)?;
        }

        // Write EKey pages
        for page_data in &ekey_pages_data {
            std::io::Write::write_all(&mut cursor, page_data)?;
        }

        // Write trailing self-describing ESpec if present
        if let Some(ref trailing) = self.trailing_espec {
            std::io::Write::write_all(&mut cursor, trailing.as_bytes())?;
        }

        Ok(data)
    }

    /// Build encoding file and compress with BLTE
    pub fn build_blte(&self) -> Result<Vec<u8>, EncodingError> {
        let uncompressed = self.build()?;

        // Create BLTE with ZLib compression
        let blte = BlteFile::single_chunk(uncompressed, crate::blte::CompressionMode::ZLib)?;

        let mut output = Vec::new();
        let mut cursor = Cursor::new(&mut output);
        blte.write_options(&mut cursor, binrw::Endian::Big, ())?;
        Ok(output)
    }

    /// Find encoding key for a content key
    ///
    /// Uses binary search on the page index to find the candidate page,
    /// then linear scan within that page.
    pub fn find_encoding(&self, content_key: &ContentKey) -> Option<EncodingKey> {
        let key_bytes = *content_key.as_bytes();

        // Binary search through the page index to find the right page.
        // Each page's first_key is the lowest key in that page, and pages
        // are sorted. We find the last page whose first_key <= our key.
        let page_idx = self
            .ckey_index
            .partition_point(|idx| idx.first_key <= key_bytes);

        // partition_point returns the first index where first_key > key,
        // so the candidate page is at page_idx - 1
        if page_idx == 0 {
            return None;
        }

        let page = &self.ckey_pages[page_idx - 1];
        for entry in &page.entries {
            if entry.content_key == *content_key {
                return entry.encoding_keys.first().copied();
            }
        }
        None
    }

    /// Find all encoding keys for a given content key
    ///
    /// Uses binary search on the page index to find the candidate page,
    /// then linear scan within that page.
    pub fn find_all_encodings(&self, content_key: &ContentKey) -> Vec<EncodingKey> {
        let key_bytes = *content_key.as_bytes();

        let page_idx = self
            .ckey_index
            .partition_point(|idx| idx.first_key <= key_bytes);

        if page_idx == 0 {
            return Vec::new();
        }

        let page = &self.ckey_pages[page_idx - 1];
        for entry in &page.entries {
            if entry.content_key == *content_key {
                return entry.encoding_keys.clone();
            }
        }
        Vec::new()
    }

    /// Find `ESpec` for an encoding key
    ///
    /// Uses binary search on the page index to find the candidate page,
    /// then linear scan within that page.
    pub fn find_espec(&self, encoding_key: &EncodingKey) -> Option<&str> {
        let key_bytes = *encoding_key.as_bytes();

        let page_idx = self
            .ekey_index
            .partition_point(|idx| idx.first_key <= key_bytes);

        if page_idx == 0 {
            return None;
        }

        let page = &self.ekey_pages[page_idx - 1];
        for entry in &page.entries {
            if entry.encoding_key == *encoding_key {
                return self.espec_table.get(entry.espec_index);
            }
        }
        None
    }

    /// Find encoding keys for multiple content keys in a single pass.
    ///
    /// Uses sort-and-merge to efficiently scan pages. Returns results
    /// in the same order as the input slice.
    pub fn batch_find_encodings(&self, content_keys: &[ContentKey]) -> Vec<Option<EncodingKey>> {
        if content_keys.is_empty() {
            return Vec::new();
        }

        // Create indexed pairs and sort by key for sequential page access
        let mut indexed: Vec<(usize, &ContentKey)> = content_keys.iter().enumerate().collect();
        indexed.sort_by(|a, b| a.1.as_bytes().cmp(b.1.as_bytes()));

        let mut results = vec![None; content_keys.len()];
        let mut key_cursor = 0;

        for (page_idx, page) in self.ckey_pages.iter().enumerate() {
            if key_cursor >= indexed.len() {
                break;
            }

            // Determine the key range for this page
            let page_first = &self.ckey_index[page_idx].first_key;
            let page_last = if page_idx + 1 < self.ckey_index.len() {
                Some(&self.ckey_index[page_idx + 1].first_key)
            } else {
                None
            };

            // Skip keys below this page
            while key_cursor < indexed.len() && indexed[key_cursor].1.as_bytes() < page_first {
                key_cursor += 1;
            }

            // Process keys that fall in this page's range
            let page_start = key_cursor;
            while key_cursor < indexed.len() {
                if let Some(next_first) = page_last
                    && indexed[key_cursor].1.as_bytes() >= next_first
                {
                    break;
                }
                key_cursor += 1;
            }

            // Match keys against page entries
            for &(orig_idx, search_key) in &indexed[page_start..key_cursor] {
                for entry in &page.entries {
                    if entry.content_key == *search_key {
                        results[orig_idx] = entry.encoding_keys.first().copied();
                        break;
                    }
                }
            }
        }

        results
    }

    /// Find all encoding keys for multiple content keys in a single pass.
    ///
    /// Returns a `Vec<Vec<EncodingKey>>` in the same order as the input.
    pub fn batch_find_all_encodings(&self, content_keys: &[ContentKey]) -> Vec<Vec<EncodingKey>> {
        if content_keys.is_empty() {
            return Vec::new();
        }

        let mut indexed: Vec<(usize, &ContentKey)> = content_keys.iter().enumerate().collect();
        indexed.sort_by(|a, b| a.1.as_bytes().cmp(b.1.as_bytes()));

        let mut results: Vec<Vec<EncodingKey>> = vec![Vec::new(); content_keys.len()];
        let mut key_cursor = 0;

        for (page_idx, page) in self.ckey_pages.iter().enumerate() {
            if key_cursor >= indexed.len() {
                break;
            }

            let page_first = &self.ckey_index[page_idx].first_key;
            let page_last = if page_idx + 1 < self.ckey_index.len() {
                Some(&self.ckey_index[page_idx + 1].first_key)
            } else {
                None
            };

            while key_cursor < indexed.len() && indexed[key_cursor].1.as_bytes() < page_first {
                key_cursor += 1;
            }

            let page_start = key_cursor;
            while key_cursor < indexed.len() {
                if let Some(next_first) = page_last
                    && indexed[key_cursor].1.as_bytes() >= next_first
                {
                    break;
                }
                key_cursor += 1;
            }

            for &(orig_idx, search_key) in &indexed[page_start..key_cursor] {
                for entry in &page.entries {
                    if entry.content_key == *search_key {
                        results[orig_idx].clone_from(&entry.encoding_keys);
                        break;
                    }
                }
            }
        }

        results
    }

    /// Find ESpec strings for multiple encoding keys in a single pass.
    ///
    /// Returns results in the same order as the input slice.
    pub fn batch_find_especs<'a>(&'a self, encoding_keys: &[EncodingKey]) -> Vec<Option<&'a str>> {
        if encoding_keys.is_empty() {
            return Vec::new();
        }

        let mut indexed: Vec<(usize, &EncodingKey)> = encoding_keys.iter().enumerate().collect();
        indexed.sort_by(|a, b| a.1.as_bytes().cmp(b.1.as_bytes()));

        let mut results = vec![None; encoding_keys.len()];
        let mut key_cursor = 0;

        for (page_idx, page) in self.ekey_pages.iter().enumerate() {
            if key_cursor >= indexed.len() {
                break;
            }

            let page_first = &self.ekey_index[page_idx].first_key;
            let page_last = if page_idx + 1 < self.ekey_index.len() {
                Some(&self.ekey_index[page_idx + 1].first_key)
            } else {
                None
            };

            while key_cursor < indexed.len() && indexed[key_cursor].1.as_bytes() < page_first {
                key_cursor += 1;
            }

            let page_start = key_cursor;
            while key_cursor < indexed.len() {
                if let Some(next_first) = page_last
                    && indexed[key_cursor].1.as_bytes() >= next_first
                {
                    break;
                }
                key_cursor += 1;
            }

            for &(orig_idx, search_key) in &indexed[page_start..key_cursor] {
                for entry in &page.entries {
                    if entry.encoding_key == *search_key {
                        results[orig_idx] = self.espec_table.get(entry.espec_index);
                        break;
                    }
                }
            }
        }

        results
    }

    /// Get total number of content keys
    pub fn ckey_count(&self) -> usize {
        self.ckey_pages.iter().map(|p| p.entries.len()).sum()
    }

    /// Get total number of encoding keys
    pub fn ekey_count(&self) -> usize {
        self.ekey_pages.iter().map(|p| p.entries.len()).sum()
    }
}

impl crate::CascFormat for EncodingFile {
    fn parse(data: &[u8]) -> Result<Self, Box<dyn std::error::Error>> {
        Self::parse(data).map_err(|e| Box::new(e) as Box<dyn std::error::Error>)
    }

    fn build(&self) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
        self.build()
            .map_err(|e| Box::new(e) as Box<dyn std::error::Error>)
    }
}

#[cfg(test)]
#[allow(clippy::expect_used, clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_variable_key_sizes() {
        let ckey_key_size = 9usize;
        let ekey_key_size = 9usize;
        let page_size = 1024usize;

        let mut ckey_page = vec![0u8; page_size];
        ckey_page[0] = 1; // key_count
        ckey_page[1..6].copy_from_slice(&[0, 0, 0, 0, 100]); // file_size 40-bit
        ckey_page[6..6 + ckey_key_size].copy_from_slice(&[2u8; 9]);
        ckey_page[6 + ckey_key_size..6 + ckey_key_size * 2].copy_from_slice(&[1u8; 9]);
        let mut ekey_page = vec![0u8; page_size];
        ekey_page[0..ekey_key_size].copy_from_slice(&[1u8; 9]);
        ekey_page[9..13].copy_from_slice(&0u32.to_be_bytes());
        ekey_page[13..18].copy_from_slice(&[0, 0, 0, 0, 100]);

        let espec = b"z\0";
        let mut data = Vec::new();
        data.extend_from_slice(b"EN");
        data.push(1);
        data.push(ckey_key_size as u8);
        data.push(ekey_key_size as u8);
        data.extend_from_slice(&1u16.to_be_bytes());
        data.extend_from_slice(&1u16.to_be_bytes());
        data.extend_from_slice(&1u32.to_be_bytes());
        data.extend_from_slice(&1u32.to_be_bytes());
        data.push(0);
        data.extend_from_slice(&(espec.len() as u32).to_be_bytes());
        data.extend_from_slice(espec);

        // CKey index: 9-byte key + 16-byte checksum
        data.extend_from_slice(&[2u8; 9]);
        data.extend_from_slice(md5::compute(&ckey_page).as_ref());
        data.extend_from_slice(&ckey_page);

        // EKey index: 9-byte key + 16-byte checksum
        data.extend_from_slice(&[1u8; 9]);
        data.extend_from_slice(md5::compute(&ekey_page).as_ref());
        data.extend_from_slice(&ekey_page);

        let parsed = EncodingFile::parse(&data).expect("variable key sizes should parse");
        assert_eq!(parsed.header.ckey_hash_size, 9);
        assert_eq!(parsed.header.ekey_hash_size, 9);
        assert_eq!(parsed.ckey_pages[0].entries.len(), 1);
        assert_eq!(parsed.ekey_pages[0].entries.len(), 1);
        assert_eq!(&parsed.ckey_index[0].first_key[..9], &[2u8; 9]);
        assert_eq!(&parsed.ekey_index[0].first_key[..9], &[1u8; 9]);

        assert_eq!(parsed.header.data_size(), data.len());

        let rebuilt = parsed.build().expect("rebuild should succeed");
        assert_eq!(rebuilt.len(), data.len());
        let reparsed = EncodingFile::parse(&rebuilt).expect("reparse should succeed");
        assert_eq!(reparsed.ckey_count(), 1);
        assert_eq!(reparsed.ekey_count(), 1);
    }
}
