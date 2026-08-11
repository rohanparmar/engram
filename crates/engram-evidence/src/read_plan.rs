use std::error::Error;
use std::fmt::{self, Debug, Display, Formatter};

use crate::{ContentSha256, PrivacyClass, StableLocator};

/// Exact half-open byte range for a future storage adapter.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ByteRange {
    start: u64,
    length: u64,
    end_exclusive: u64,
}

impl ByteRange {
    /// Construct a non-empty range without integer wraparound.
    ///
    /// # Errors
    ///
    /// Returns [`ReadPlanError::EmptyByteRange`] for zero length or
    /// [`ReadPlanError::ByteRangeOverflow`] when `start + length` exceeds
    /// `u64::MAX`.
    pub fn new(start: u64, length: u64) -> Result<Self, ReadPlanError> {
        if length == 0 {
            return Err(ReadPlanError::EmptyByteRange);
        }
        let end_exclusive = start
            .checked_add(length)
            .ok_or(ReadPlanError::ByteRangeOverflow)?;
        Ok(Self {
            start,
            length,
            end_exclusive,
        })
    }

    #[must_use]
    pub const fn start(self) -> u64 {
        self.start
    }

    #[must_use]
    pub const fn length(self) -> u64 {
        self.length
    }

    #[must_use]
    pub const fn end_exclusive(self) -> u64 {
        self.end_exclusive
    }
}

/// Provisional physical extent for a read chosen by a future selector.
///
/// This is not a public wire or persistence contract. It intentionally does
/// not decide whether log time, publish time, source order, per-channel order,
/// or frame facts are authoritative.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ProvisionalReadExtent {
    WholeObject,
    ByteRange(ByteRange),
}

/// Provisional, hash-bound plan for a future I/O adapter.
///
/// This type is deliberately event-independent and must not be persisted as a
/// replacement for canonical evidence metadata.
#[derive(Clone, Eq, PartialEq)]
pub struct ProvisionalReadPlan {
    locator: StableLocator,
    expected_content: ContentSha256,
    extent: ProvisionalReadExtent,
    privacy: PrivacyClass,
}

impl Debug for ProvisionalReadPlan {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        let locator_kind = match &self.locator {
            StableLocator::Local(_) => "local",
            StableLocator::S3Compatible(_) => "s3-compatible",
        };
        formatter
            .debug_struct("ProvisionalReadPlan")
            .field("locator_kind", &locator_kind)
            .field("expected_content", &self.expected_content)
            .field("extent", &self.extent)
            .field("privacy", &self.privacy)
            .finish()
    }
}

impl ProvisionalReadPlan {
    #[must_use]
    pub const fn new(
        locator: StableLocator,
        expected_content: ContentSha256,
        extent: ProvisionalReadExtent,
        privacy: PrivacyClass,
    ) -> Self {
        Self {
            locator,
            expected_content,
            extent,
            privacy,
        }
    }

    #[must_use]
    pub const fn locator(&self) -> &StableLocator {
        &self.locator
    }

    #[must_use]
    pub const fn expected_content(&self) -> ContentSha256 {
        self.expected_content
    }

    #[must_use]
    pub const fn extent(&self) -> ProvisionalReadExtent {
        self.extent
    }

    #[must_use]
    pub const fn privacy(&self) -> PrivacyClass {
        self.privacy
    }
}

/// Provisional read-plan construction failure.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ReadPlanError {
    EmptyByteRange,
    ByteRangeOverflow,
}

impl Display for ReadPlanError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::EmptyByteRange => "byte range must not be empty",
            Self::ByteRangeOverflow => "byte range exceeds the unsigned 64-bit address space",
        })
    }
}

impl Error for ReadPlanError {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{LocalLocator, MAX_SAFE_DIAGNOSTIC_BYTES};

    #[test]
    fn byte_ranges_reject_empty_and_overflow_boundaries() {
        assert_eq!(ByteRange::new(0, 0), Err(ReadPlanError::EmptyByteRange));
        assert_eq!(
            ByteRange::new(u64::MAX, 1),
            Err(ReadPlanError::ByteRangeOverflow)
        );
        assert_eq!(
            ByteRange::new(u64::MAX - 1, 2),
            Err(ReadPlanError::ByteRangeOverflow)
        );

        let last_byte = ByteRange::new(u64::MAX - 1, 1).unwrap();
        assert_eq!(last_byte.start(), u64::MAX - 1);
        assert_eq!(last_byte.length(), 1);
        assert_eq!(last_byte.end_exclusive(), u64::MAX);

        for start in [0, 1, u64::MAX / 2, u64::MAX - 1] {
            let range = ByteRange::new(start, 1).unwrap();
            assert_eq!(range.end_exclusive() - range.start(), range.length());
        }
    }

    #[test]
    fn provisional_plan_debug_is_redacted_and_bounded() {
        let path = "p".repeat(crate::bounded::MAX_LOCAL_RELATIVE_PATH_BYTES);
        let plan = ProvisionalReadPlan::new(
            StableLocator::Local(LocalLocator::new("private-root", &path).unwrap()),
            ContentSha256::digest(b"private evidence"),
            ProvisionalReadExtent::ByteRange(ByteRange::new(u64::MAX - 1, 1).unwrap()),
            PrivacyClass::SafetyCritical,
        );
        let debug = format!("{plan:?}");
        assert!(!debug.contains("private-root"));
        assert!(!debug.contains(&path));
        assert!(debug.len() <= MAX_SAFE_DIAGNOSTIC_BYTES);
    }
}
