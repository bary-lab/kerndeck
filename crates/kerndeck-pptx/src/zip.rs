//! Pure-Rust PKZIP 2.0 archive writer & verifier using `kerndeck_core::compress`.

use kerndeck_core::compress::{crc32, deflate_raw, inflate_raw};

pub struct ZipWriter {
    buf: Vec<u8>,
    central: Vec<CentralRecord>,
}

struct CentralRecord {
    name: Vec<u8>,
    crc: u32,
    comp_size: u32,
    uncomp_size: u32,
    method: u16,
    local_offset: u32,
}

impl Default for ZipWriter {
    fn default() -> Self {
        Self::new()
    }
}

impl ZipWriter {
    pub fn new() -> Self {
        Self {
            buf: Vec::with_capacity(16384),
            central: Vec::new(),
        }
    }

    pub fn add_file(&mut self, name: &str, data: &[u8]) {
        let crc = crc32(data);
        let compressed = deflate_raw(data, 6);
        let (method, payload): (u16, &[u8]) = if compressed.len() < data.len() {
            (8, &compressed)
        } else {
            (0, data)
        };
        let name_bytes = name.as_bytes();
        let local_offset = self.buf.len() as u32;

        // Local file header (30 bytes + name)
        self.buf.extend_from_slice(&0x0403_4B50_u32.to_le_bytes());
        self.buf.extend_from_slice(&20u16.to_le_bytes()); // version needed: 2.0
        self.buf.extend_from_slice(&0x0800u16.to_le_bytes()); // UTF-8 filename flag
        self.buf.extend_from_slice(&method.to_le_bytes());
        self.buf.extend_from_slice(&0u16.to_le_bytes()); // mod time
        self.buf.extend_from_slice(&0x5981u16.to_le_bytes()); // mod date
        self.buf.extend_from_slice(&crc.to_le_bytes());
        self.buf.extend_from_slice(&(payload.len() as u32).to_le_bytes());
        self.buf.extend_from_slice(&(data.len() as u32).to_le_bytes());
        self.buf.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
        self.buf.extend_from_slice(&0u16.to_le_bytes()); // extra len
        self.buf.extend_from_slice(name_bytes);
        self.buf.extend_from_slice(payload);

        self.central.push(CentralRecord {
            name: name_bytes.to_vec(),
            crc,
            comp_size: payload.len() as u32,
            uncomp_size: data.len() as u32,
            method,
            local_offset,
        });
    }

    pub fn finish(mut self) -> Vec<u8> {
        let cd_offset = self.buf.len() as u32;
        for rec in &self.central {
            self.buf.extend_from_slice(&0x0201_4B50_u32.to_le_bytes());
            self.buf.extend_from_slice(&20u16.to_le_bytes()); // version made by
            self.buf.extend_from_slice(&20u16.to_le_bytes()); // version needed
            self.buf.extend_from_slice(&0x0800u16.to_le_bytes()); // UTF-8 flag
            self.buf.extend_from_slice(&rec.method.to_le_bytes());
            self.buf.extend_from_slice(&0u16.to_le_bytes());
            self.buf.extend_from_slice(&0x5981u16.to_le_bytes());
            self.buf.extend_from_slice(&rec.crc.to_le_bytes());
            self.buf.extend_from_slice(&rec.comp_size.to_le_bytes());
            self.buf.extend_from_slice(&rec.uncomp_size.to_le_bytes());
            self.buf.extend_from_slice(&(rec.name.len() as u16).to_le_bytes());
            self.buf.extend_from_slice(&0u16.to_le_bytes()); // extra
            self.buf.extend_from_slice(&0u16.to_le_bytes()); // comment
            self.buf.extend_from_slice(&0u16.to_le_bytes()); // disk start
            self.buf.extend_from_slice(&0u16.to_le_bytes()); // int attrs
            self.buf.extend_from_slice(&0u32.to_le_bytes()); // ext attrs
            self.buf.extend_from_slice(&rec.local_offset.to_le_bytes());
            self.buf.extend_from_slice(&rec.name);
        }
        let cd_size = self.buf.len() as u32 - cd_offset;
        let count = self.central.len() as u16;

        // End of Central Directory (22 bytes)
        self.buf.extend_from_slice(&0x0605_4B50_u32.to_le_bytes());
        self.buf.extend_from_slice(&0u16.to_le_bytes()); // disk num
        self.buf.extend_from_slice(&0u16.to_le_bytes()); // cd disk
        self.buf.extend_from_slice(&count.to_le_bytes());
        self.buf.extend_from_slice(&count.to_le_bytes());
        self.buf.extend_from_slice(&cd_size.to_le_bytes());
        self.buf.extend_from_slice(&cd_offset.to_le_bytes());
        self.buf.extend_from_slice(&0u16.to_le_bytes()); // comment len
        self.buf
    }
}

#[derive(Debug, Clone)]
pub struct ZipEntry {
    pub name: String,
    pub data: Vec<u8>,
}

/// Parse and verify CRC32 checksums of every entry in a ZIP buffer.
pub fn read_zip_entries(bytes: &[u8]) -> Result<Vec<ZipEntry>, String> {
    if bytes.len() < 22 {
        return Err("ZIP too short".to_string());
    }
    // Locate EOCD
    let mut eocd = None;
    let search_start = bytes.len().saturating_sub(65_557);
    for i in (search_start..=bytes.len() - 22).rev() {
        if &bytes[i..i + 4] == b"PK\x05\x06" {
            eocd = Some(i);
            break;
        }
    }
    let eocd_off = eocd.ok_or("missing ZIP EOCD signature")?;
    let total_entries = u16::from_le_bytes([bytes[eocd_off + 10], bytes[eocd_off + 11]]) as usize;
    let cd_off = u32::from_le_bytes([
        bytes[eocd_off + 16],
        bytes[eocd_off + 17],
        bytes[eocd_off + 18],
        bytes[eocd_off + 19],
    ]) as usize;

    let mut pos = cd_off;
    let max_entries = bytes.len() / 46;
    let mut out = Vec::with_capacity(total_entries.min(max_entries));
    for _ in 0..total_entries {
        let Some(hdr_end) = pos.checked_add(46) else {
            return Err("Central Directory offset overflow".to_string());
        };
        if hdr_end > bytes.len() || &bytes[pos..pos + 4] != b"PK\x01\x02" {
            return Err("invalid Central Directory entry".to_string());
        }
        let method = u16::from_le_bytes([bytes[pos + 10], bytes[pos + 11]]);
        let expected_crc = u32::from_le_bytes([
            bytes[pos + 16],
            bytes[pos + 17],
            bytes[pos + 18],
            bytes[pos + 19],
        ]);
        let comp_size = u32::from_le_bytes([
            bytes[pos + 20],
            bytes[pos + 21],
            bytes[pos + 22],
            bytes[pos + 23],
        ]) as usize;
        let name_len = u16::from_le_bytes([bytes[pos + 28], bytes[pos + 29]]) as usize;
        let extra_len = u16::from_le_bytes([bytes[pos + 30], bytes[pos + 31]]) as usize;
        let comment_len = u16::from_le_bytes([bytes[pos + 32], bytes[pos + 33]]) as usize;
        let local_off = u32::from_le_bytes([
            bytes[pos + 42],
            bytes[pos + 43],
            bytes[pos + 44],
            bytes[pos + 45],
        ]) as usize;

        let Some(name_end) = hdr_end.checked_add(name_len) else {
            return Err("ZIP entry name length overflow".to_string());
        };
        let Some(next_pos) = name_end.checked_add(extra_len).and_then(|v| v.checked_add(comment_len)) else {
            return Err("Central Directory entry length overflow".to_string());
        };
        if next_pos > bytes.len() {
            return Err("truncated Central Directory entry".to_string());
        }

        let name = std::str::from_utf8(&bytes[hdr_end..name_end])
            .map_err(|_| "non-UTF8 ZIP entry name")?
            .to_string();
        pos = next_pos;

        let Some(local_hdr_end) = local_off.checked_add(30) else {
            return Err(format!("local header offset overflow for {name}"));
        };
        if local_hdr_end > bytes.len() || &bytes[local_off..local_off + 4] != b"PK\x03\x04" {
            return Err(format!("invalid local header for {name}"));
        }
        let l_name_len = u16::from_le_bytes([bytes[local_off + 26], bytes[local_off + 27]]) as usize;
        let l_extra_len = u16::from_le_bytes([bytes[local_off + 28], bytes[local_off + 29]]) as usize;
        let Some(data_start) = local_hdr_end
            .checked_add(l_name_len)
            .and_then(|v| v.checked_add(l_extra_len))
        else {
            return Err(format!("local header length overflow for {name}"));
        };
        let Some(data_end) = data_start.checked_add(comp_size) else {
            return Err(format!("payload size overflow for {name}"));
        };
        if data_end > bytes.len() {
            return Err(format!("truncated payload for {name}"));
        }
        let raw = &bytes[data_start..data_end];
        let data = match method {
            0 => raw.to_vec(),
            8 => inflate_raw(raw)?,
            m => return Err(format!("unsupported ZIP method {m} for {name}")),
        };
        if crc32(&data) != expected_crc {
            return Err(format!("CRC32 mismatch for {name}"));
        }
        out.push(ZipEntry { name, data });
    }
    Ok(out)
}
