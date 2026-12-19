//! Read only ZIP metadata. RAG performs extraction and validates the ROM at launch.

use super::library::rom_platform;
use crate::catalog::Platform;
use std::io::{BufReader, Read, Seek, SeekFrom};
use std::path::Path;

const MAX_ROM: u32 = 64 << 20;

fn short(bytes: &[u8], offset: usize) -> u16 {
    u16::from_le_bytes([bytes[offset], bytes[offset + 1]])
}

fn long(bytes: &[u8], offset: usize) -> u32 {
    u32::from(short(bytes, offset)) | (u32::from(short(bytes, offset + 2)) << 16)
}

pub(super) fn platform(mut file: impl Read + Seek) -> Option<Platform> {
    let mut signature = [0; 4];
    file.read_exact(&mut signature).ok()?;
    if &signature != b"PK\x03\x04" {
        return None;
    }
    // A classic ZIP ends in a 22-byte record and at most a 65,535-byte comment.
    let size = file.seek(SeekFrom::End(0)).ok()?;
    let mut tail = vec![0; size.min(22 + u16::MAX as u64) as usize];
    let start = size - tail.len() as u64;
    file.seek(SeekFrom::Start(start)).ok()?;
    file.read_exact(&mut tail).ok()?;
    let end = tail.windows(22).enumerate().rev().find_map(|(i, w)| {
        (&w[..4] == b"PK\x05\x06" && i + 22 + usize::from(short(w, 20)) == tail.len()).then_some(i)
    })?;
    let record = &tail[end..];
    let count = short(record, 10);
    let length = u64::from(long(record, 12));
    let offset = u64::from(long(record, 16));
    if long(record, 4) != 0
        || short(record, 8) != count
        || offset + length != start + end as u64
        || length > 8 << 20
    {
        return None;
    }
    file.seek(SeekFrom::Start(offset)).ok()?;
    let mut directory = BufReader::new(file.take(length));
    let mut header = [0; 46];
    for _ in 0..count {
        directory.read_exact(&mut header).ok()?;
        if &header[..4] != b"PK\x01\x02" {
            return None;
        }
        let mut name = vec![0; usize::from(short(&header, 28))];
        directory.read_exact(&mut name).ok()?;
        let skip = u64::from(short(&header, 30)) + u64::from(short(&header, 32));
        if std::io::copy(&mut (&mut directory).take(skip), &mut std::io::sink()).ok()? != skip {
            return None;
        }
        if name.ends_with(b"/") {
            continue;
        }
        let name = String::from_utf8_lossy(&name);
        let Some(platform) = Path::new(name.as_ref())
            .extension()
            .and_then(|s| s.to_str())
            .and_then(rom_platform)
        else {
            continue;
        };
        let size = long(&header, 24);
        return ((1..=MAX_ROM).contains(&size)
            && short(&header, 8) & 1 == 0
            && matches!(short(&header, 10), 0 | 8))
        .then_some(platform);
    }
    None
}
