//! Closed provenance profiles. No input-selected parser fallback or trust grant.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum NativeProfile {
    Fceb11b,
    Aa9aad6,
}

impl NativeProfile {
    pub(crate) const fn revision(self) -> &'static str {
        match self {
            Self::Fceb11b => "fceb11b0879f276d4a7094dfaada74a9c7df1810",
            Self::Aa9aad6 => "aa9aad6a476f25ed869e459bd1fc2b495bc46d0f",
        }
    }

    pub(crate) const fn verification(self) -> &'static str {
        match self {
            Self::Fceb11b => "homewalk-fceb11b-native-verification/v1",
            Self::Aa9aad6 => "homewalk-aa9aad6-native-verification/v1",
        }
    }

    pub(crate) const fn installation(self) -> &'static str {
        match self {
            Self::Fceb11b => "engram.homewalk-native-installation/v1",
            Self::Aa9aad6 => "engram.homewalk-native-installation/v2",
        }
    }

    pub(crate) const fn consent_authority(self) -> &'static str {
        match self {
            Self::Fceb11b => "engram.current-consent-authority/v1",
            Self::Aa9aad6 => "engram.current-consent-authority/v2",
        }
    }
}
