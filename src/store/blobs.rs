//! File bytes on disk: `<root>/<sha[0..2]>/<sha[2..4]>/<sha>`, one copy per hash (SPEC section 6).
//! Sync std I/O only; the API runs it inside `spawn_blocking`. The domain never sees this module:
//! it handles hashes and sizes, so replacing the folder with S3 means replacing this file.

use std::fs::{self, File};
use std::io::{self, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use sha2::{Digest, Sha256};

use crate::domain::attachments::is_sha256_hex;

static TMP_COUNTER: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone)]
pub struct FsBlobs {
    root: PathBuf,
}

impl FsBlobs {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    fn path(&self, sha: &str) -> PathBuf {
        self.root.join(&sha[0..2]).join(&sha[2..4]).join(sha)
    }

    /// Starts a temp file next to the final location so the last step is a rename on one disk.
    pub fn begin(&self) -> io::Result<BlobWriter> {
        let dir = self.root.join("tmp");
        fs::create_dir_all(&dir)?;
        let n = TMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        let tmp = dir.join(format!("upload-{}-{n}", std::process::id()));
        Ok(BlobWriter {
            file: Some(File::create(&tmp)?),
            tmp,
            root: self.root.clone(),
            hasher: Sha256::new(),
            size: 0,
        })
    }

    /// The file and its length, or None when the hash is malformed or no such blob exists.
    pub fn open(&self, sha: &str) -> io::Result<Option<(File, u64)>> {
        if !is_sha256_hex(sha) {
            return Ok(None);
        }
        match File::open(self.path(sha)) {
            Ok(f) => {
                let len = f.metadata()?.len();
                Ok(Some((f, len)))
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e),
        }
    }
}

/// Hashes while it writes. Dropped without `finish`, the temp file is removed.
pub struct BlobWriter {
    file: Option<File>,
    tmp: PathBuf,
    root: PathBuf,
    hasher: Sha256,
    size: u64,
}

impl BlobWriter {
    pub fn size(&self) -> u64 {
        self.size
    }

    pub fn write(&mut self, chunk: &[u8]) -> io::Result<()> {
        self.hasher.update(chunk);
        self.size += chunk.len() as u64;
        self.file
            .as_mut()
            .expect("open until finish")
            .write_all(chunk)
    }

    /// Moves the file into place and returns `(sha256 hex, size)`. When that hash is already
    /// stored the temp file is dropped, so identical bytes live once.
    pub fn finish(mut self) -> io::Result<(String, u64)> {
        let mut file = self.file.take().expect("open until finish");
        file.flush()?;
        drop(file);
        let sha: String = self
            .hasher
            .clone()
            .finalize()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        let dest = FsBlobs::new(self.root.clone()).path(&sha);
        if !dest.exists() {
            fs::create_dir_all(dest.parent().expect("has parent"))?;
            // A parallel upload of the same bytes may win the race: then the file exists, which is fine.
            if let Err(e) = fs::rename(&self.tmp, &dest)
                && !dest.exists()
            {
                return Err(e);
            }
        }
        Ok((sha, self.size))
    }
}

impl Drop for BlobWriter {
    fn drop(&mut self) {
        self.file.take();
        let _ = fs::remove_file(&self.tmp);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp_root(name: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("trib-blobs-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&p);
        p
    }

    fn put(b: &FsBlobs, bytes: &[u8]) -> (String, u64) {
        let mut w = b.begin().unwrap();
        w.write(&bytes[..bytes.len() / 2]).unwrap();
        w.write(&bytes[bytes.len() / 2..]).unwrap();
        w.finish().unwrap()
    }

    #[test]
    fn stores_by_hash_once_and_reads_back() {
        let root = tmp_root("once");
        let b = FsBlobs::new(&root);
        let (sha, size) = put(&b, b"hello");
        assert_eq!(
            sha,
            "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824"
        );
        assert_eq!(size, 5);
        assert_eq!(put(&b, b"hello").0, sha);
        let file = root.join("2c").join("f2").join(&sha);
        assert!(file.is_file());
        assert_eq!(fs::read(&file).unwrap(), b"hello");
        assert_eq!(b.open(&sha).unwrap().unwrap().1, 5);
        // only the one blob and an empty tmp folder remain
        assert_eq!(fs::read_dir(root.join("tmp")).unwrap().count(), 0);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn dropped_writer_leaves_nothing_and_bad_hashes_never_touch_disk() {
        let root = tmp_root("drop");
        let b = FsBlobs::new(&root);
        let mut w = b.begin().unwrap();
        w.write(b"abc").unwrap();
        drop(w);
        assert_eq!(fs::read_dir(root.join("tmp")).unwrap().count(), 0);
        let (sha, _) = put(&b, b"x");
        assert!(b.open(&sha.to_uppercase()).unwrap().is_none());
        assert!(b.open("../../etc/passwd").unwrap().is_none());
        assert!(b.open(&format!("../{}", &sha[..61])).unwrap().is_none());
        assert!(b.open(&"0".repeat(64)).unwrap().is_none());
        let _ = fs::remove_dir_all(&root);
    }
}
