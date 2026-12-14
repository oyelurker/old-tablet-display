use super::*;
use std::{
    fs,
    io::{Read, Write},
    path::PathBuf,
};

fn directory() -> Result<PathBuf> {
    Ok(
        PathBuf::from(std::env::var_os("LOCALAPPDATA").ok_or("LOCALAPPDATA missing")?)
            .join("old-tablet-display"),
    )
}
fn marker() -> Result<PathBuf> {
    Ok(directory()?.join("pending-layout.bin"))
}

pub fn pending() -> bool {
    marker().is_ok_and(|p| p.exists())
}

// The file lock is released by Windows even on forced termination.
pub(super) fn lock() -> Result<fs::File> {
    let dir = directory()?;
    fs::create_dir_all(&dir)?;
    let f = fs::File::options()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(dir.join("layout.lock"))?;
    f.try_lock()
        .map_err(|_| "Another session owns the display layout")?;
    Ok(f)
}

const MAGIC: &[u8] = b"OTDCCD01";
const LIMIT: usize = 1024 * 1024;
fn checksum(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf29ce484222325, |h, b| {
        (h ^ u64::from(*b)).wrapping_mul(0x100000001b3)
    })
}

// Keep the original CCD buffers. Typed Rust struct copies may discard padding
// or unused union bytes, so serialize directly from zero-filled API storage.
pub(super) fn query(flags: QUERY_DISPLAY_CONFIG_FLAGS) -> Result<Layout> {
    for _ in 0..5 {
        let (mut np, mut nm) = (0, 0);
        unsafe { GetDisplayConfigBufferSizes(flags, &mut np, &mut nm).ok()? };
        let mut paths = vec![0u64; np as usize * size_of::<Path>() / 8];
        let mut modes = vec![0u64; nm as usize * size_of::<Mode>() / 8];
        let code = unsafe {
            QueryDisplayConfig(
                flags,
                &mut np,
                paths.as_mut_ptr().cast(),
                &mut nm,
                modes.as_mut_ptr().cast(),
                None,
            )
        };
        if code == windows::Win32::Foundation::ERROR_INSUFFICIENT_BUFFER {
            continue;
        }
        code.ok()?;
        let mut raw = MAGIC.to_vec();
        for n in [np, nm] {
            raw.extend(n.to_le_bytes())
        }
        for (data, len) in [
            (&paths, np as usize * size_of::<Path>()),
            (&modes, nm as usize * size_of::<Mode>()),
        ] {
            // Both CCD types are pointer-free, at most 8-byte aligned.
            raw.extend_from_slice(unsafe {
                std::slice::from_raw_parts(data.as_ptr().cast::<u8>(), len)
            });
        }
        raw.extend(checksum(&raw).to_le_bytes());
        return decode(raw);
    }
    Err("Display layout is changing. Retry when stable.".into())
}
const _: () = assert!(
    size_of::<Path>() % 8 == 0
        && size_of::<Mode>() % 8 == 0
        && align_of::<Path>() <= 8
        && align_of::<Mode>() <= 8
);

fn decode(raw: Vec<u8>) -> Result<Layout> {
    if raw.len() < 24
        || raw.len() > LIMIT
        || !raw.starts_with(MAGIC)
        || raw[raw.len() - 8..] != checksum(&raw[..raw.len() - 8]).to_le_bytes()
    {
        return Err("Invalid display recovery file".into());
    }
    let np = u32::from_le_bytes(raw[8..12].try_into()?) as usize;
    let nm = u32::from_le_bytes(raw[12..16].try_into()?) as usize;
    if np > 4096 || nm > 8192 || np * size_of::<Path>() + nm * size_of::<Mode>() + 24 != raw.len() {
        return Err("Invalid display buffer sizes".into());
    }
    let (p, m) = raw[16..raw.len() - 8].split_at(np * size_of::<Path>());
    // CCD records consist only of integers, integer newtypes and unions of
    // those types. Every bit pattern is valid. Validate indices before use.
    let paths = p
        .chunks_exact(size_of::<Path>())
        .map(|b| unsafe { b.as_ptr().cast::<Path>().read_unaligned() })
        .collect();
    let modes = m
        .chunks_exact(size_of::<Mode>())
        .map(|b| unsafe { b.as_ptr().cast::<Mode>().read_unaligned() })
        .collect();
    Ok(Layout { paths, modes, raw })
}

pub(super) fn save(layout: &Layout) -> Result<()> {
    save_to(layout, marker()?)
}
fn save_to(layout: &Layout, path: PathBuf) -> Result<()> {
    if path.try_exists()? {
        return Err("Restore Previous Display Layout before extending".into());
    }
    let tmp = path.with_extension("tmp");
    let mut file = fs::File::create(&tmp)?;
    file.write_all(&layout.raw)?;
    file.sync_all()?;
    drop(file);
    fs::rename(tmp, path)?;
    Ok(())
}
pub(super) fn clear() -> Result<()> {
    Ok(fs::remove_file(marker()?)?)
}
pub(super) fn load() -> Result<Layout> {
    load_from(marker()?)
}
fn load_from(path: PathBuf) -> Result<Layout> {
    let mut bytes = Vec::new();
    fs::File::open(path)?
        .take(LIMIT as u64 + 1)
        .read_to_end(&mut bytes)?;
    decode(bytes)
}

#[test]
fn rejects_truncated_or_modified_records() {
    assert!(decode(vec![0; 12]).is_err());
    let mut record = MAGIC.to_vec();
    record.extend([0; 8]);
    record.extend(checksum(&record).to_le_bytes());
    record[8] = 1;
    assert!(decode(record).is_err());
}

#[test]
fn recovery_file_survives_reopen_and_refuses_overwrite() -> Result<()> {
    let path = std::env::temp_dir().join(format!("otd-test-{}.bin", std::process::id()));
    let mut record = MAGIC.to_vec();
    record.extend(1u32.to_le_bytes());
    record.extend(1u32.to_le_bytes());
    record.resize(16 + size_of::<Path>() + size_of::<Mode>(), 0);
    record.extend(checksum(&record).to_le_bytes());
    let layout = decode(record)?;
    save_to(&layout, path.clone())?;
    let recovered = load_from(path.clone())?;
    assert_eq!(layout.raw, recovered.raw);
    assert!(save_to(&layout, path.clone()).is_err());
    assert!(recovered.check_snapshot().is_err());
    assert!(path.exists());
    fs::remove_file(path)?;
    Ok(())
}
