use std::error::Error;
use std::fmt::{self, Display, Formatter};

const NANOS_PER_SECOND: i128 = 1_000_000_000;
const NANOS_PER_SECOND_U32: u32 = 1_000_000_000;

/// Exact signed nanoseconds from a source-defined epoch.
///
/// No clock, epoch, timezone, or ordering authority is implied. Adapters retain
/// the raw value and separately identify whether it was log or publish time.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct RawNanoseconds(i128);

impl RawNanoseconds {
    /// Preserve an already-normalized exact signed count.
    #[must_use]
    pub const fn new(value: i128) -> Self {
        Self(value)
    }

    /// Compose signed whole seconds and a non-negative subsecond component.
    ///
    /// # Errors
    ///
    /// Returns [`RawTimeError::InvalidSubsecond`] when `subsecond_nanos` is one
    /// second or more, or [`RawTimeError::Overflow`] when the exact value does
    /// not fit in `i128`.
    pub fn from_seconds_and_subsecond_nanos(
        seconds: i128,
        subsecond_nanos: u32,
    ) -> Result<Self, RawTimeError> {
        if subsecond_nanos >= NANOS_PER_SECOND_U32 {
            return Err(RawTimeError::InvalidSubsecond {
                actual: subsecond_nanos,
            });
        }
        seconds
            .checked_mul(NANOS_PER_SECOND)
            .and_then(|whole| whole.checked_add(i128::from(subsecond_nanos)))
            .map(Self)
            .ok_or(RawTimeError::Overflow)
    }

    /// Return the exact signed count.
    #[must_use]
    pub const fn get(self) -> i128 {
        self.0
    }

    /// Add a signed nanosecond delta without wrapping.
    ///
    /// # Errors
    ///
    /// Returns [`RawTimeError::Overflow`] when the exact sum does not fit.
    pub fn checked_add(self, delta: i128) -> Result<Self, RawTimeError> {
        self.0
            .checked_add(delta)
            .map(Self)
            .ok_or(RawTimeError::Overflow)
    }

    /// Subtract a signed nanosecond delta without wrapping.
    ///
    /// # Errors
    ///
    /// Returns [`RawTimeError::Overflow`] when the exact difference does not
    /// fit.
    pub fn checked_sub(self, delta: i128) -> Result<Self, RawTimeError> {
        self.0
            .checked_sub(delta)
            .map(Self)
            .ok_or(RawTimeError::Overflow)
    }
}

/// Exact-time construction failure.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RawTimeError {
    InvalidSubsecond { actual: u32 },
    Overflow,
}

impl Display for RawTimeError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSubsecond { actual } => {
                write!(
                    formatter,
                    "subsecond nanoseconds must be below 1000000000; received {actual}"
                )
            }
            Self::Overflow => formatter.write_str("raw nanosecond arithmetic overflow"),
        }
    }
}

impl Error for RawTimeError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signed_values_and_subseconds_are_exact() {
        assert_eq!(RawNanoseconds::new(-1).get(), -1);
        assert_eq!(
            RawNanoseconds::from_seconds_and_subsecond_nanos(-1, 1)
                .unwrap()
                .get(),
            -999_999_999
        );
        assert_eq!(
            RawNanoseconds::from_seconds_and_subsecond_nanos(0, 999_999_999)
                .unwrap()
                .get(),
            999_999_999
        );
    }

    #[test]
    fn hostile_arithmetic_never_wraps() {
        assert_eq!(
            RawNanoseconds::new(i128::MAX).checked_add(1),
            Err(RawTimeError::Overflow)
        );
        assert_eq!(
            RawNanoseconds::new(i128::MIN).checked_sub(1),
            Err(RawTimeError::Overflow)
        );
        assert_eq!(
            RawNanoseconds::from_seconds_and_subsecond_nanos(i128::MAX, 0),
            Err(RawTimeError::Overflow)
        );
        assert_eq!(
            RawNanoseconds::from_seconds_and_subsecond_nanos(0, 1_000_000_000),
            Err(RawTimeError::InvalidSubsecond {
                actual: 1_000_000_000
            })
        );

        for value in [i128::MIN, -1, 0, 1, i128::MAX] {
            assert_eq!(RawNanoseconds::new(value).get(), value);
        }
    }
}
