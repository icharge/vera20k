//! Worlds of one match are packed against an earlier one. A recording's minutes
//! and a viewer's points use this; it goes with the player into the simulation
//! crate's own tests.

use anyhow::{Result, ensure};

/// Covers the largest minute together with its dictionary, the first minute.
/// zstd takes less for smaller blocks. A smaller window would leave most of
/// the dictionary out of reach and store a large map's worlds almost whole.
const WINDOW_LOG: u32 = 27;

/// A world is mostly the world before it: `dictionary` is an earlier one.
pub(in crate::sim::replay) fn compress(
    raw: &[u8],
    dictionary: &[u8],
    level: i32,
) -> Result<Vec<u8>> {
    let mut writer = zstd::bulk::Compressor::new(level)?;
    writer.window_log(WINDOW_LOG)?;
    // The ordinary match tables forget all but the last few million
    // positions. The long-distance one covers a whole large world.
    writer.long_distance_matching(true)?;
    writer
        .context_mut()
        .ref_prefix(dictionary)
        .map_err(|code| anyhow::anyhow!("zstd error {code:#x}"))?;
    Ok(writer.compress(raw)?)
}

/// The `len` bytes that [`compress`] was given.
pub(in crate::sim::replay) fn decompress(
    data: &[u8],
    len: usize,
    dictionary: &[u8],
) -> Result<Vec<u8>> {
    let mut decoder = zstd::bulk::Decompressor::with_dictionary(dictionary)?;
    decoder.window_log_max(WINDOW_LOG)?;
    let bytes = decoder.decompress(data, len)?;
    ensure!(bytes.len() == len, "bad replay block length");
    Ok(bytes)
}
