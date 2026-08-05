/// Storage, routing, visibility, retention, and audit classification.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum PrivacyClass {
    Public,
    SiteInternal,
    Personal,
    SensitivePersonal,
    RestrictedOperational,
    SafetyCritical,
}

impl PrivacyClass {
    /// Return the strictest classification represented by `classes`.
    ///
    /// Empty input returns `None` rather than inventing a permissive default.
    #[must_use]
    pub fn strictest(classes: impl IntoIterator<Item = Self>) -> Option<Self> {
        classes.into_iter().reduce(Self::stricter)
    }

    /// Return the stricter of two classifications.
    #[must_use]
    pub const fn stricter(self, other: Self) -> Self {
        if self.rank() >= other.rank() {
            self
        } else {
            other
        }
    }

    pub(crate) const fn is_within(self, maximum: Self) -> bool {
        self.rank() <= maximum.rank()
    }

    const fn rank(self) -> u8 {
        match self {
            Self::Public => 1,
            Self::SiteInternal => 2,
            Self::Personal => 3,
            Self::SensitivePersonal => 4,
            Self::RestrictedOperational => 5,
            Self::SafetyCritical => 6,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [PrivacyClass; 6] = [
        PrivacyClass::Public,
        PrivacyClass::SiteInternal,
        PrivacyClass::Personal,
        PrivacyClass::SensitivePersonal,
        PrivacyClass::RestrictedOperational,
        PrivacyClass::SafetyCritical,
    ];

    #[test]
    fn aggregation_is_strictest_commutative_and_idempotent() {
        assert_eq!(PrivacyClass::strictest([]), None);
        for &left in &ALL {
            assert_eq!(PrivacyClass::strictest([left]), Some(left));
            assert_eq!(left.stricter(left), left);
            for &right in &ALL {
                assert_eq!(left.stricter(right), right.stricter(left));
                for &third in &ALL {
                    assert_eq!(
                        left.stricter(right).stricter(third),
                        left.stricter(right.stricter(third))
                    );
                }
            }
        }

        for rotation in 0..ALL.len() {
            let permuted = ALL.iter().cycle().skip(rotation).take(ALL.len()).copied();
            assert_eq!(
                PrivacyClass::strictest(permuted),
                Some(PrivacyClass::SafetyCritical)
            );
        }
    }
}
