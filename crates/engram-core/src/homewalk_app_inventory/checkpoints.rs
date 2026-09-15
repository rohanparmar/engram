//! Original native checkpoint chain and byte ranges, never file recovery.

use super::AppInventoryError as Error;
use sha2::{Digest, Sha256};
use std::fmt;

/// Checked retained chain only. The path-dependent native scope preimage is not
/// reconstructed, and this object grants no permission or physical qualification.
pub struct AppCheckpointJournal {
    count: u64,
    mcap_bytes: u64,
    scope: [u8; 32],
    head: [u8; 32],
}
impl fmt::Debug for AppCheckpointJournal {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("AppCheckpointJournal([REDACTED])")
    }
}
impl AppCheckpointJournal {
    #[must_use]
    pub const fn record_count(&self) -> u64 {
        self.count
    }
    #[must_use]
    pub const fn mcap_bytes(&self) -> u64 {
        self.mcap_bytes
    }
    /// Recorded scope digest, not proof of its absent original-path preimage.
    #[must_use]
    pub const fn recorded_scope_sha256(&self) -> &[u8; 32] {
        &self.scope
    }
    #[must_use]
    pub const fn final_checkpoint_sha256(&self) -> &[u8; 32] {
        &self.head
    }
}

/// Check every original HWMCAPJ1 record, CRC, transaction range and parent/hash
/// link through its sole final sealed record. Budgets are explicit; both input
/// byte arrays are bounded at 64 MiB. This does not open/truncate/recover files,
/// validate MCAP structure, reconstruct native capabilities or authorize a read.
/// # Errors
/// Rejects excessive input/records, malformed/trailing data, sequence/range/CRC
/// or hash inconsistencies, changing recorded scope, missing final seal or a
/// final head different from the retained terminal's declared checkpoint head.
pub fn verify_app_checkpoint_journal(
    journal: &[u8],
    mcap: &[u8],
    expected_head: &[u8; 32],
    maximum_journal_bytes: usize,
    maximum_records: usize,
) -> Result<AppCheckpointJournal, Error> {
    verify_journal(
        journal,
        mcap,
        expected_head,
        maximum_journal_bytes,
        maximum_records,
        64 * 1_048_576,
    )
}

/// Check the explicitly selected bounded source's unchanged HWMCAPJ1 chain.
/// Only the complete MCAP byte ceiling increases to 512 MiB; journal/record
/// ceilings and every original chain check remain unchanged. This verifies
/// retained byte ranges, never MCAP structure, recovery, authority or qualification.
/// # Errors
/// Returns the same value-free failures as [`verify_app_checkpoint_journal`].
pub fn verify_bounded_app_checkpoint_journal(
    journal: &[u8],
    mcap: &[u8],
    expected_head: &[u8; 32],
    maximum_journal_bytes: usize,
    maximum_records: usize,
) -> Result<AppCheckpointJournal, Error> {
    verify_journal(
        journal,
        mcap,
        expected_head,
        maximum_journal_bytes,
        maximum_records,
        512 * 1_048_576,
    )
}

fn verify_journal(
    journal: &[u8],
    mcap: &[u8],
    expected_head: &[u8; 32],
    maximum_journal_bytes: usize,
    maximum_records: usize,
    maximum_mcap_bytes: usize,
) -> Result<AppCheckpointJournal, Error> {
    if maximum_journal_bytes == 0
        || maximum_records == 0
        || journal.len() > maximum_journal_bytes.min(64 * 1_048_576)
        || mcap.len() > maximum_mcap_bytes
    {
        return Err(Error::ResourceLimit);
    }
    let records = journal
        .strip_prefix(b"HWMCAPJ1")
        .ok_or(Error::InvalidJournal)?;
    check(!mcap.is_empty() && !records.is_empty() && records.len() % 225 == 0)?;
    let count = records.len() / 225;
    if count > maximum_records.min(1_000_000) {
        return Err(Error::ResourceLimit);
    }
    let mut previous = [0; 32];
    let mut scope = None;
    let mut end = 0_u64;
    for (index, record) in records.chunks_exact(225).enumerate() {
        check(record[..4] == 221_u32.to_le_bytes())?;
        let body = &record[4..221];
        check(record[221..] == crc32fast::hash(body).to_le_bytes())?;
        let sequence =
            u64::from_le_bytes(body[0..8].try_into().map_err(|_| Error::InvalidJournal)?);
        let start = u64::from_le_bytes(body[8..16].try_into().map_err(|_| Error::InvalidJournal)?);
        let next = u64::from_le_bytes(body[16..24].try_into().map_err(|_| Error::InvalidJournal)?);
        check(
            sequence == index as u64 + 1
                && start == end
                && next > start
                && next <= mcap.len() as u64
                && body[24] == u8::from(index + 1 == count)
                && body[153..185] == previous,
        )?;
        let recorded_scope: [u8; 32] =
            body[25..57].try_into().map_err(|_| Error::InvalidJournal)?;
        check(scope.is_none_or(|scope| scope == recorded_scope))?;
        scope = Some(recorded_scope);
        let range = mcap
            .get(
                usize::try_from(start).map_err(|_| Error::InvalidJournal)?
                    ..usize::try_from(next).map_err(|_| Error::InvalidJournal)?,
            )
            .ok_or(Error::InvalidJournal)?;
        let transaction: [u8; 32] = Sha256::digest(range).into();
        check(body[121..153] == transaction)?;
        let mut checkpoint = Sha256::new();
        checkpoint.update(b"homewalk-mcap-checkpoint-v1\0");
        checkpoint.update(&body[..185]);
        let head: [u8; 32] = checkpoint.finalize().into();
        check(body[185..217] == head)?;
        previous = head;
        end = next;
    }
    check(end == mcap.len() as u64 && &previous == expected_head)?;
    Ok(AppCheckpointJournal {
        count: count as u64,
        mcap_bytes: end,
        scope: scope.ok_or(Error::InvalidJournal)?,
        head: previous,
    })
}

fn check(valid: bool) -> Result<(), Error> {
    if valid {
        Ok(())
    } else {
        Err(Error::InvalidJournal)
    }
}
