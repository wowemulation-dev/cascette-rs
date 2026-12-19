#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

//! Validate local `.idx` index files against the hardened V7 reader and the
//! IDX builder round-trip.
//!
//! For every `Data/data/*.idx` file this example:
//!
//! 1. Loads the file with the hardened reader (header guarded-block hash,
//!    bucket match, field-length checks, segment size, sorted-section hash,
//!    update-section size and entry hash guards).
//! 2. Reports the bucket, filename version, stored segment size, and entry
//!    count.
//! 3. Re-saves the index through the builder into a temporary directory and
//!    reloads it. The manager is configured with the opposite segment-size
//!    class, so the round-trip also proves that a loaded file keeps its own
//!    segment size instead of being rewritten with the manager default.
//!
//! Exits non-zero if any file fails to load, fails to round-trip, or changes
//! its segment size.
//!
//! Environment variables:
//!   CASCETTE_WOW_PATH  Path to a local WoW installation root (required)
//!
//! Usage:
//!   CASCETTE_WOW_PATH=~/Downloads/battle.net/wow_classic/1.13.2.31650.windows-win64 \
//!     cargo run -p cascette-client-storage --features local-install \
//!     --example validate_indices

mod common;

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::process::ExitCode;

use cascette_client_storage::index::{IndexManager, SEGMENT_SIZE_CURRENT, SEGMENT_SIZE_LEGACY};

/// Result of validating and round-tripping one index file.
struct FileReport {
    bucket: u8,
    version: u32,
    segment_size: u64,
    entries: usize,
}

/// Read the segment size stored in the V2 header (file offset 16..24).
fn stored_segment_size(path: &Path) -> Option<u64> {
    let bytes = fs::read(path).ok()?;
    let segment = bytes.get(16..24)?;
    Some(u64::from_le_bytes(segment.try_into().ok()?))
}

/// Snapshot every visible entry (sorted + update sections merged).
fn entry_snapshot(manager: &IndexManager) -> BTreeMap<[u8; 9], (u16, u32, u32)> {
    manager
        .iter_entries()
        .map(|(_, entry)| {
            (
                entry.key,
                (
                    entry.archive_location.archive_id,
                    entry.archive_location.archive_offset,
                    entry.size,
                ),
            )
        })
        .collect()
}

/// Parse the bucket and version from a `{bucket:02x}{version:08x}.idx` name.
fn parse_name(file_name: &str) -> Option<(u8, u32)> {
    if file_name.len() != 14 {
        return None;
    }
    let bucket = u8::from_str_radix(&file_name[0..2], 16).ok()?;
    let version = u32::from_str_radix(&file_name[2..10], 16).ok()?;
    Some((bucket, version))
}

fn validate_file(path: &Path) -> Result<FileReport, String> {
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| "unreadable file name".to_string())?;
    let (bucket, version) = parse_name(name).ok_or_else(|| {
        "file name does not match the 10-hex-digit bucket/version .idx pattern".to_string()
    })?;

    let original_segment =
        stored_segment_size(path).ok_or_else(|| "cannot read stored segment size".to_string())?;

    // Configure the round-trip manager with the opposite segment-size class:
    // the saved file must keep the segment size of the original.
    let manager_segment = if original_segment == SEGMENT_SIZE_LEGACY {
        SEGMENT_SIZE_CURRENT
    } else {
        SEGMENT_SIZE_LEGACY
    };

    let temp_dir = tempfile::tempdir().map_err(|e| format!("tempdir: {e}"))?;
    let mut manager = IndexManager::with_segment_size(temp_dir.path(), manager_segment);
    manager
        .load_index(bucket, path)
        .map_err(|e| format!("load failed: {e}"))?;

    let before = entry_snapshot(&manager);
    manager
        .save_all()
        .map_err(|e| format!("save failed: {e}"))?;

    // save_all names re-saved files {bucket:02x}00000001.idx.
    let saved_path = temp_dir.path().join(format!("{bucket:02x}00000001.idx"));
    let saved_segment = stored_segment_size(&saved_path)
        .ok_or_else(|| "saved file is missing the segment size field".to_string())?;
    if saved_segment != original_segment {
        return Err(format!(
            "segment size changed on save: {original_segment:#x} -> {saved_segment:#x}"
        ));
    }

    let mut reloaded = IndexManager::with_segment_size(temp_dir.path(), manager_segment);
    reloaded
        .load_index(bucket, &saved_path)
        .map_err(|e| format!("reload of saved file failed: {e}"))?;

    let after = entry_snapshot(&reloaded);
    if before != after {
        return Err(format!(
            "entry mismatch after round-trip: {} entries before, {} after",
            before.len(),
            after.len()
        ));
    }

    Ok(FileReport {
        bucket,
        version,
        segment_size: original_segment,
        entries: before.len(),
    })
}

fn main() -> ExitCode {
    let data_path = common::data_path();
    println!("Validating index files in {}", data_path.display());

    let mut idx_files: Vec<_> = match fs::read_dir(&data_path) {
        Ok(entries) => entries
            .filter_map(std::result::Result::ok)
            .map(|e| e.path())
            .filter(|p| {
                p.extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("idx"))
                    && p.file_name()
                        .is_some_and(|n| n.to_string_lossy().len() == 14)
            })
            .collect(),
        Err(e) => {
            eprintln!("cannot read {}: {e}", data_path.display());
            return ExitCode::FAILURE;
        }
    };
    idx_files.sort();

    if idx_files.is_empty() {
        eprintln!("no .idx files found in {}", data_path.display());
        return ExitCode::FAILURE;
    }

    let mut failures = 0usize;
    let mut legacy = 0usize;
    let mut current = 0usize;
    let mut custom = 0usize;
    let mut total_entries = 0usize;

    for path in &idx_files {
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("?");
        match validate_file(path) {
            Ok(report) => {
                let class = match report.segment_size {
                    SEGMENT_SIZE_LEGACY => {
                        legacy += 1;
                        "legacy"
                    }
                    SEGMENT_SIZE_CURRENT => {
                        current += 1;
                        "current"
                    }
                    _ => {
                        custom += 1;
                        "custom"
                    }
                };
                total_entries += report.entries;
                println!(
                    "OK   {name}  bucket={:02x} version={:08x} entries={:<7} segment={:#x} ({class})",
                    report.bucket, report.version, report.entries, report.segment_size
                );
            }
            Err(e) => {
                failures += 1;
                println!("FAIL {name}  {e}");
            }
        }
    }

    println!();
    println!(
        "Summary: {} files, {} ok, {} failed, {} entries",
        idx_files.len(),
        idx_files.len() - failures,
        failures,
        total_entries
    );
    println!(
        "Segment sizes: legacy ({SEGMENT_SIZE_LEGACY:#x}) = {legacy}, current ({SEGMENT_SIZE_CURRENT:#x}) = {current}, custom = {custom}"
    );

    if failures > 0 {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}
