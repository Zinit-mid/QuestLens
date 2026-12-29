//! Crimson Desert (BlackSpace Engine 2.04+) archive format reader.
//! Ported from Zinit-mid/Viet-hoa (`cd_dinh_dang.rs`):
//! - Group folder (e.g. `0008`, `0012`, `0020`) = `0.pamt` (index) + `N.paz` (data)
//! - Entries may be ChaCha20-encrypted (key derived from `hashlittle(filename, 0xC5EDE)`) and LZ4 block-compressed.
//! - Read-only on stock game files; mods are exported cleanly as DMM JSON patches or loose mods.

use std::collections::HashMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

fn u32_le(d: &[u8], o: usize) -> Result<u32, String> {
    d.get(o..o + 4)
        .map(|b| u32::from_le_bytes(b.try_into().unwrap()))
        .ok_or_else(|| format!("File .pamt hỏng: đọc quá cuối tại vị trí {}", o))
}

pub fn hashlittle(data: &[u8], initval: u32) -> u32 {
    let mut n = data.len();
    let mut a = 0xDEADBEEFu32.wrapping_add(n as u32).wrapping_add(initval);
    let (mut b, mut c) = (a, a);
    let mut o = 0;
    let w = |o: usize| u32::from_le_bytes(data[o..o + 4].try_into().unwrap());
    while n > 12 {
        a = a.wrapping_add(w(o));
        b = b.wrapping_add(w(o + 4));
        c = c.wrapping_add(w(o + 8));
        a = a.wrapping_sub(c);
        a ^= c.rotate_left(4);
        c = c.wrapping_add(b);
        b = b.wrapping_sub(a);
        b ^= a.rotate_left(6);
        a = a.wrapping_add(c);
        c = c.wrapping_sub(b);
        c ^= b.rotate_left(8);
        b = b.wrapping_add(a);
        a = a.wrapping_sub(c);
        a ^= c.rotate_left(16);
        c = c.wrapping_add(b);
        b = b.wrapping_sub(a);
        b ^= a.rotate_left(19);
        a = a.wrapping_add(c);
        c = c.wrapping_sub(b);
        c ^= b.rotate_left(4);
        b = b.wrapping_add(a);
        o += 12;
        n -= 12;
    }
    if n == 0 {
        return c;
    }
    let mut tail = [0u8; 12];
    tail[..n].copy_from_slice(&data[o..]);
    let t = |i: usize| u32::from_le_bytes(tail[i * 4..i * 4 + 4].try_into().unwrap());
    let (w0, w1, w2) = (t(0), t(1), t(2));
    let m = u32::MAX;
    if n >= 9 {
        c = c.wrapping_add(w2 & (m >> (8 * (12 - n))));
    }
    if n >= 8 {
        b = b.wrapping_add(w1);
    } else if n >= 5 {
        b = b.wrapping_add(w1 & (m >> (8 * (8 - n))));
    }
    if n >= 4 {
        a = a.wrapping_add(w0);
    } else {
        a = a.wrapping_add(w0 & (m >> (8 * (4 - n))));
    }
    c ^= b;
    c = c.wrapping_sub(b.rotate_left(14));
    a ^= c;
    a = a.wrapping_sub(c.rotate_left(11));
    b ^= a;
    b = b.wrapping_sub(a.rotate_left(25));
    c ^= b;
    c = c.wrapping_sub(b.rotate_left(16));
    a ^= c;
    a = a.wrapping_sub(c.rotate_left(4));
    b ^= a;
    b = b.wrapping_sub(a.rotate_left(14));
    c ^= b;
    c = c.wrapping_sub(b.rotate_left(24));
    c
}

fn key_iv(filename: &str) -> ([u32; 8], [u32; 4]) {
    let base = filename
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(filename)
        .to_lowercase();
    let seed = hashlittle(base.as_bytes(), 0x000C_5EDE);
    let root = seed ^ 0x6061_6263;
    let d = [
        0, 0x0A0A0A0A, 0x0C0C0C0C, 0x06060606, 0x0E0E0E0E, 0x0A0A0A0A, 0x06060606, 0x02020202,
    ];
    (d.map(|x| root ^ x), [seed; 4])
}

/// Symmetric ChaCha20 cipher used by Crimson Desert `.paz` entries.
pub fn chacha20(data: &[u8], filename: &str) -> Vec<u8> {
    let (k, iv) = key_iv(filename);
    let mut out = data.to_vec();
    for (block_idx, chunk) in out.chunks_mut(64).enumerate() {
        let mut s = [0u32; 16];
        s[..4].copy_from_slice(&[0x61707865, 0x3320646E, 0x79622D32, 0x6B206574]);
        s[4..12].copy_from_slice(&k);
        s[12] = iv[0].wrapping_add(block_idx as u32);
        s[13..].copy_from_slice(&iv[1..]);
        let mut x = s;
        for _ in 0..10 {
            for [a, b, c, d] in [
                [0, 4, 8, 12],
                [1, 5, 9, 13],
                [2, 6, 10, 14],
                [3, 7, 11, 15],
                [0, 5, 10, 15],
                [1, 6, 11, 12],
                [2, 7, 8, 13],
                [3, 4, 9, 14],
            ] {
                x[a] = x[a].wrapping_add(x[b]);
                x[d] = (x[d] ^ x[a]).rotate_left(16);
                x[c] = x[c].wrapping_add(x[d]);
                x[b] = (x[b] ^ x[c]).rotate_left(12);
                x[a] = x[a].wrapping_add(x[b]);
                x[d] = (x[d] ^ x[a]).rotate_left(8);
                x[c] = x[c].wrapping_add(x[d]);
                x[b] = (x[b] ^ x[c]).rotate_left(7);
            }
        }
        let mut stream = [0u8; 64];
        for i in 0..16 {
            stream[i * 4..i * 4 + 4].copy_from_slice(&x[i].wrapping_add(s[i]).to_le_bytes());
        }
        for (p, q) in chunk.iter_mut().zip(stream) {
            *p ^= q;
        }
    }
    out
}

pub fn lz4_decompress(src: &[u8], expected_len: usize) -> Result<Vec<u8>, String> {
    let d = lz4_flex::block::decompress(src, expected_len)
        .map_err(|e| format!("Lỗi giải nén LZ4: {}", e))?;
    if d.len() != expected_len {
        return Err("LZ4: sai kích thước sau giải nén".into());
    }
    Ok(d)
}

#[derive(Clone, Debug)]
pub struct PamtEntry {
    pub name: String,
    pub dir: String,
    pub ext: String,
    pub offset: u32,
    pub compressed_size: u32,
    pub original_size: u32,
    pub paz_index: u32,
    pub compression_type: u8,
    pub encryption_type: u8,
}

fn read_varint(d: &[u8], mut o: usize) -> Result<(u32, usize), String> {
    let (mut v, mut s) = (0u32, 0);
    loop {
        let b = *d.get(o).ok_or_else(|| "File .pamt hỏng (varint)".to_string())?;
        o += 1;
        if s < 32 {
            v |= ((b & 0x7F) as u32) << s;
        }
        s += 7;
        if b < 0x80 {
            return Ok((v, o));
        }
    }
}

type NameTree = HashMap<u32, (Option<u32>, String)>;

fn read_tree(d: &[u8], mut o: usize, size: usize) -> Result<(NameTree, usize), String> {
    let start = o;
    let mut nodes = HashMap::new();
    while o < start + size {
        let pos = (o - start) as u32;
        let (back, o2) = read_varint(d, o)?;
        let len = *d.get(o2).ok_or_else(|| "File .pamt hỏng (tree)".to_string())? as usize;
        let seg = d
            .get(o2 + 1..o2 + 1 + len)
            .ok_or_else(|| "File .pamt hỏng (segment)".to_string())?;
        let parent = (back != 0).then(|| pos.wrapping_sub(back));
        nodes.insert(pos, (parent, String::from_utf8_lossy(seg).into_owned()));
        o = o2 + 1 + len;
    }
    Ok((nodes, o))
}

fn resolve_tree_path(nodes: &NameTree, mut cur: Option<u32>) -> String {
    let mut parts = Vec::new();
    while let Some(k) = cur {
        let Some((parent, seg)) = nodes.get(&k) else {
            break;
        };
        parts.push(seg.as_str());
        cur = *parent;
        if parts.len() > 512 {
            break;
        }
    }
    parts.reverse();
    parts.concat()
}

/// Parses a Crimson Desert `0.pamt` index file.
pub fn read_pamt(pamt_path: &Path) -> Result<Vec<PamtEntry>, String> {
    let d = std::fs::read(pamt_path)
        .map_err(|e| format!("Không đọc được {}: {}", pamt_path.display(), e))?;
    let mut o = 4;
    let num_paz = u32_le(&d, o)? as usize;
    o += 12;
    for i in 0..num_paz {
        o += 8 + if i + 1 < num_paz { 4 } else { 0 };
    }
    let dir_tree_size = u32_le(&d, o)? as usize;
    let (dir_nodes, o2) = read_tree(&d, o + 4, dir_tree_size)?;
    let name_tree_size = u32_le(&d, o2)? as usize;
    let (name_nodes, mut o) = read_tree(&d, o2 + 4, name_tree_size)?;
    let num_dirs = u32_le(&d, o)? as usize;
    o += 8;

    let mut dir_ranges = Vec::with_capacity(num_dirs);
    for i in 0..num_dirs {
        let b = o + 16 * i;
        dir_ranges.push([u32_le(&d, b)?, u32_le(&d, b + 4)?, u32_le(&d, b + 8)?]);
    }
    o += num_dirs * 16;

    let mut entries = Vec::new();
    let mut ext_indices = Vec::new();
    while o + 20 <= d.len() {
        let name_id = u32_le(&d, o)?;
        if !name_nodes.contains_key(&name_id) {
            break;
        }
        let flags = u32_le(&d, o + 16)?;
        entries.push(PamtEntry {
            name: resolve_tree_path(&name_nodes, Some(name_id)),
            dir: String::new(),
            ext: String::new(),
            offset: u32_le(&d, o + 4)?,
            compressed_size: u32_le(&d, o + 8)?,
            original_size: u32_le(&d, o + 12)?,
            paz_index: flags & 0xFFFF,
            compression_type: ((flags >> 16) & 0x0F) as u8,
            encryption_type: ((flags >> 20) & 0x0F) as u8,
        });
        ext_indices.push((flags >> 24) as usize);
        o += 20;
    }

    let exts: Vec<String> = if o + 4 <= d.len() {
        d[o + 4..]
            .split(|&b| b == 0)
            .map(|x| String::from_utf8_lossy(x).into_owned())
            .collect()
    } else {
        vec![String::new()]
    };

    for [dir_id, start, count] in dir_ranges {
        if count > 0 && dir_nodes.contains_key(&dir_id) {
            let dir_str = resolve_tree_path(&dir_nodes, Some(dir_id));
            for entry in entries.iter_mut().skip(start as usize).take(count as usize) {
                entry.dir = dir_str.clone();
            }
        }
    }
    for (entry, ext_idx) in entries.iter_mut().zip(ext_indices) {
        entry.ext = exts.get(ext_idx).cloned().unwrap_or_default();
    }

    Ok(entries)
}

/// Reads, decrypts (ChaCha20), and decompresses (LZ4) an entry from a Crimson Desert group folder.
pub fn read_paz_entry(group_dir: &Path, entry: &PamtEntry) -> Result<Vec<u8>, String> {
    let paz_path = group_dir.join(format!("{}.paz", entry.paz_index));
    let mut fh =
        File::open(&paz_path).map_err(|e| format!("Không mở được {}: {}", paz_path.display(), e))?;
    fh.seek(SeekFrom::Start(entry.offset as u64))
        .map_err(|e| format!("Lỗi seek {}: {}", paz_path.display(), e))?;
    let mut buf = vec![0u8; entry.compressed_size as usize];
    fh.read_exact(&mut buf)
        .map_err(|e| format!("Lỗi đọc {}: {}", paz_path.display(), e))?;

    if entry.encryption_type != 0 {
        buf = chacha20(&buf, &format!("{}{}", entry.name, entry.ext));
    }
    if entry.compression_type == 2 {
        buf = lz4_decompress(&buf, entry.original_size as usize)?;
    }
    Ok(buf)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hashlittle_and_chacha20_roundtrip() {
        assert_eq!(hashlittle(b"", 0), 0xdeadbeef);
        assert_eq!(hashlittle(b"Four score and seven years ago", 0), 0x17770551);
        let data: Vec<u8> = (0..256u32).map(|i| (i * 11) as u8).collect();
        let enc = chacha20(&data, "inventory.staticinfobody");
        assert_ne!(enc, data);
        assert_eq!(chacha20(&enc, "INVENTORY.STATICINFOBODY"), data);
    }
}
