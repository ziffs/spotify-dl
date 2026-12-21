use std::{path::PathBuf, time::Duration};

use anyhow::{ Result};
use librespot::{core::{Session, SpotifyUri, error::ErrorKind}, metadata::Metadata};
use tokio::time::sleep;

pub(crate) fn clean_invalid_characters<S>(input: S) -> String
where
    S: AsRef<str>,
{
    let invalid_chars = ['<', '>', ':', '\'', '"', '/', '\\', '|', '?', '*'];
    input
        .as_ref()
        .chars()
        .filter(|&c| !invalid_chars.contains(&c) && !c.is_control())
        .collect()
}

const DOT_PATH: &str = ".spotify-dl";

pub fn get_dot_path() -> Result<PathBuf> {
    let path = dirs::home_dir()
        .map(|p| p.join(DOT_PATH))
        .ok_or(anyhow::anyhow!("Could not find home directory"))?;
    std::fs::create_dir_all(&path)?;
    Ok(path)
}

pub async fn get_metadata_with_retry<M>(
    session: &Session,
    id: &SpotifyUri,
) -> Result<M, librespot::core::Error>
where
    M: Metadata,
{
    let mut attempt = 0;
    let base_delay = Duration::from_millis(500);
    let max_retries = 10;

    loop {
        match M::get(session, id).await {
            Ok(meta) => return Ok(meta),
            Err(err) if is_resource_exhausted(&err) && attempt < max_retries => {
                attempt += 1;
                // Exponential backoff (capped so it doesn't explode)
                let factor = 1u32 << attempt.min(6);
                let wait_for = base_delay * factor;
                tracing::warn!("Rate-Limited on metadata, waiting {:.2}: {err:?}", wait_for.as_secs_f32());
                sleep(wait_for).await;
            }
            Err(err) => return Err(err),
        }
    }
}

fn is_resource_exhausted(err: &librespot::core::Error) -> bool {
    // Check `librespot_core::Error`'s kind/source chain depending on your version.
    // Common pattern if `Error` wraps or converts from `std::io::Error` / `ErrorKind`:
    matches!(err.kind, ErrorKind::ResourceExhausted)
}
