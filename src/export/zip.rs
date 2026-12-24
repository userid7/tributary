//! A small streaming zip writer: every file stored (no compression), sizes and CRC32 written
//! after the data (a data descriptor), so nothing is buffered and nothing is read twice.
//! shortcut: no Zip64, so one file or the whole archive over 4 GiB, or 65535 files, is an error; add Zip64 records if a space ever needs it.

use std::io::{self, Write};

use crate::domain::tickets::sprints::date_from_days;

const LOCAL: u32 = 0x0403_4b50;
const DESCRIPTOR: u32 = 0x0807_4b50;
const CENTRAL: u32 = 0x0201_4b50;
const END: u32 = 0x0605_4b50;
/// Bit 3: sizes follow the data. Bit 11: names are UTF-8.
const FLAGS: u16 = 0x0008 | 0x0800;

const TABLE: [u32; 256] = {
    let mut t = [0u32; 256];
    let mut i = 0;
    while i < 256 {
        let mut c = i as u32;
        let mut k = 0;
        while k < 8 {
            c = if c & 1 == 1 {
                0xEDB8_8320 ^ (c >> 1)
            } else {
                c >> 1
            };
            k += 1;
        }
        t[i] = c;
        i += 1;
    }
    t
};

#[derive(Clone, Copy)]
pub struct Crc32(u32);

impl Crc32 {
    pub fn new() -> Self {
        Self(0xFFFF_FFFF)
    }

    pub fn update(&mut self, data: &[u8]) {
        for &b in data {
            self.0 = TABLE[((self.0 ^ u32::from(b)) & 0xFF) as usize] ^ (self.0 >> 8);
        }
    }

    pub fn finish(self) -> u32 {
        !self.0
    }
}

struct Done {
    name: String,
    crc: u32,
    size: u32,
    offset: u32,
}

struct Open {
    name: String,
    crc: Crc32,
    size: u64,
    offset: u32,
}

pub struct ZipWriter<W: Write> {
    out: W,
    pos: u64,
    done: Vec<Done>,
    open: Option<Open>,
    dos: (u16, u16),
}

fn too_big() -> io::Error {
    io::Error::other("the export is too large for a zip file (4 GiB or 65535 files)")
}

impl<W: Write> ZipWriter<W> {
    /// `unix_secs` is the modified time stored for every file.
    pub fn new(out: W, unix_secs: i64) -> Self {
        let (day, secs) = (unix_secs.div_euclid(86_400), unix_secs.rem_euclid(86_400));
        let date = date_from_days(day);
        let mut p = date.split('-').map(|n| n.parse::<i64>().unwrap_or(0));
        let (y, m, d) = (
            p.next().unwrap_or(1980),
            p.next().unwrap_or(1),
            p.next().unwrap_or(1),
        );
        let dos_date = (((y.max(1980) - 1980) << 9) | (m << 5) | d) as u16;
        let dos_time = (((secs / 3600) << 11) | ((secs % 3600 / 60) << 5) | (secs % 60 / 2)) as u16;
        Self {
            out,
            pos: 0,
            done: Vec::new(),
            open: None,
            dos: (dos_time, dos_date),
        }
    }

    fn put(&mut self, bytes: &[u8]) -> io::Result<()> {
        self.out.write_all(bytes)?;
        self.pos += bytes.len() as u64;
        Ok(())
    }

    /// Starts a file; the previous one must be ended.
    pub fn start(&mut self, name: &str) -> io::Result<()> {
        assert!(self.open.is_none(), "end the open file first");
        let offset = u32::try_from(self.pos).map_err(|_| too_big())?;
        if self.done.len() >= usize::from(u16::MAX) {
            return Err(too_big());
        }
        let mut h = Vec::with_capacity(30 + name.len());
        h.extend(LOCAL.to_le_bytes());
        h.extend(20u16.to_le_bytes());
        h.extend(FLAGS.to_le_bytes());
        h.extend(0u16.to_le_bytes()); // stored
        h.extend(self.dos.0.to_le_bytes());
        h.extend(self.dos.1.to_le_bytes());
        h.extend([0u8; 12]); // crc and sizes: in the descriptor
        h.extend(
            u16::try_from(name.len())
                .map_err(|_| too_big())?
                .to_le_bytes(),
        );
        h.extend(0u16.to_le_bytes());
        h.extend(name.as_bytes());
        self.put(&h)?;
        self.open = Some(Open {
            name: name.to_string(),
            crc: Crc32::new(),
            size: 0,
            offset,
        });
        Ok(())
    }

    pub fn write(&mut self, data: &[u8]) -> io::Result<()> {
        let open = self.open.as_mut().expect("start a file first");
        open.crc.update(data);
        open.size += data.len() as u64;
        self.put(data)
    }

    pub fn end(&mut self) -> io::Result<()> {
        let o = self.open.take().expect("start a file first");
        let size = u32::try_from(o.size).map_err(|_| too_big())?;
        let crc = o.crc.finish();
        let mut d = Vec::with_capacity(16);
        d.extend(DESCRIPTOR.to_le_bytes());
        d.extend(crc.to_le_bytes());
        d.extend(size.to_le_bytes());
        d.extend(size.to_le_bytes());
        self.put(&d)?;
        self.done.push(Done {
            name: o.name,
            crc,
            size,
            offset: o.offset,
        });
        Ok(())
    }

    /// Writes the central directory and returns the sink.
    pub fn finish(mut self) -> io::Result<W> {
        assert!(self.open.is_none(), "end the open file first");
        let start = u32::try_from(self.pos).map_err(|_| too_big())?;
        for f in std::mem::take(&mut self.done) {
            let mut c = Vec::with_capacity(46 + f.name.len());
            c.extend(CENTRAL.to_le_bytes());
            c.extend(20u16.to_le_bytes()); // made by
            c.extend(20u16.to_le_bytes()); // needed
            c.extend(FLAGS.to_le_bytes());
            c.extend(0u16.to_le_bytes());
            c.extend(self.dos.0.to_le_bytes());
            c.extend(self.dos.1.to_le_bytes());
            c.extend(f.crc.to_le_bytes());
            c.extend(f.size.to_le_bytes());
            c.extend(f.size.to_le_bytes());
            c.extend((f.name.len() as u16).to_le_bytes());
            c.extend([0u8; 12]); // extra, comment, disk, internal and external attributes
            c.extend(f.offset.to_le_bytes());
            c.extend(f.name.as_bytes());
            self.put(&c)?;
            self.done.push(f);
        }
        let size = u32::try_from(self.pos).map_err(|_| too_big())? - start;
        let n = self.done.len() as u16;
        let mut e = Vec::with_capacity(22);
        e.extend(END.to_le_bytes());
        e.extend([0u8; 4]); // disk numbers
        e.extend(n.to_le_bytes());
        e.extend(n.to_le_bytes());
        e.extend(size.to_le_bytes());
        e.extend(start.to_le_bytes());
        e.extend(0u16.to_le_bytes());
        self.put(&e)?;
        self.out.flush()?;
        Ok(self.out)
    }
}

/// Reads an archive the way an unzip tool does; for tests of this module and of the callers.
#[cfg(test)]
pub mod reader {
    use super::*;

    pub fn u16_at(b: &[u8], i: usize) -> usize {
        usize::from(u16::from_le_bytes([b[i], b[i + 1]]))
    }

    pub fn u32_at(b: &[u8], i: usize) -> u32 {
        u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]])
    }

    /// Reads the archive the way an unzip tool does: end record, central directory, then each
    /// file by its offset. Checks the CRC and both copies of the size.
    pub fn read_back(zip: &[u8]) -> Vec<(String, Vec<u8>)> {
        let end = zip.len() - 22;
        assert_eq!(u32_at(zip, end), END);
        let (n, cd_size, cd_at) = (
            u16_at(zip, end + 10),
            u32_at(zip, end + 12) as usize,
            u32_at(zip, end + 16) as usize,
        );
        assert_eq!(
            cd_at + cd_size,
            end,
            "the directory ends where the end record starts"
        );
        let (mut at, mut out) = (cd_at, Vec::new());
        for _ in 0..n {
            assert_eq!(u32_at(zip, at), CENTRAL);
            assert_eq!(u16_at(zip, at + 10), 0, "stored");
            let (crc, csize, usize_) = (
                u32_at(zip, at + 16),
                u32_at(zip, at + 20),
                u32_at(zip, at + 24),
            );
            assert_eq!(csize, usize_);
            let (nlen, xlen, clen) = (
                u16_at(zip, at + 28),
                u16_at(zip, at + 30),
                u16_at(zip, at + 32),
            );
            let local = u32_at(zip, at + 42) as usize;
            let name = String::from_utf8(zip[at + 46..at + 46 + nlen].to_vec()).unwrap();
            assert_eq!(u32_at(zip, local), LOCAL);
            assert_eq!(u16_at(zip, local + 6) & 0x0808, 0x0808);
            let data_at = local + 30 + u16_at(zip, local + 26) + u16_at(zip, local + 28);
            let data = zip[data_at..data_at + csize as usize].to_vec();
            let mut check = Crc32::new();
            check.update(&data);
            assert_eq!(check.finish(), crc);
            // The descriptor right after the data repeats them.
            let d = data_at + data.len();
            assert_eq!(
                (u32_at(zip, d), u32_at(zip, d + 4), u32_at(zip, d + 8)),
                (DESCRIPTOR, crc, csize)
            );
            out.push((name, data));
            at += 46 + nlen + xlen + clen;
        }
        assert_eq!(at, cd_at + cd_size);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::reader::{read_back, u16_at, u32_at};
    use super::*;

    fn crc(data: &[u8]) -> u32 {
        let mut c = Crc32::new();
        c.update(data);
        c.finish()
    }

    #[test]
    fn crc32_matches_known_vectors() {
        assert_eq!(crc(b""), 0);
        assert_eq!(crc(b"a"), 0xE8B7_BE43);
        assert_eq!(crc(b"123456789"), 0xCBF4_3926);
        assert_eq!(
            crc(b"The quick brown fox jumps over the lazy dog"),
            0x414F_A339
        );
        // Fed in pieces gives the same answer.
        let mut c = Crc32::new();
        c.update(b"1234");
        c.update(b"56789");
        assert_eq!(c.finish(), 0xCBF4_3926);
    }

    #[test]
    fn archive_reads_back_with_names_bytes_and_crc() {
        // 2026-12-25 10:30:42 UTC
        let mut z = ZipWriter::new(Vec::new(), 1_798_194_642);
        z.start("a.md").unwrap();
        z.write(b"hello ").unwrap();
        z.write(b"world").unwrap();
        z.end().unwrap();
        z.start("dir/Caf\u{e9} \u{65e5}\u{672c}.md").unwrap();
        z.end().unwrap(); // an empty file
        z.start("attachments/big.bin").unwrap();
        let big: Vec<u8> = (0..70_000u32).map(|i| (i % 251) as u8).collect();
        for chunk in big.chunks(4096) {
            z.write(chunk).unwrap();
        }
        z.end().unwrap();
        let zip = z.finish().unwrap();

        let files = read_back(&zip);
        assert_eq!(files.len(), 3);
        assert_eq!(files[0], ("a.md".to_string(), b"hello world".to_vec()));
        assert_eq!(
            files[1],
            ("dir/Caf\u{e9} \u{65e5}\u{672c}.md".to_string(), Vec::new())
        );
        assert_eq!(files[2], ("attachments/big.bin".to_string(), big));
        // DOS time of the first local header: 10:30:42 and 2026-12-25.
        assert_eq!(u16_at(&zip, 10), (10 << 11) | (30 << 5) | 21);
        assert_eq!(u16_at(&zip, 12), ((2026 - 1980) << 9) | (12 << 5) | 25);
    }

    #[test]
    fn empty_archive_is_just_an_end_record() {
        let zip = ZipWriter::new(Vec::new(), 0).finish().unwrap();
        assert_eq!(zip.len(), 22);
        assert_eq!(u32_at(&zip, 0), END);
        assert!(read_back(&zip).is_empty());
    }
}
