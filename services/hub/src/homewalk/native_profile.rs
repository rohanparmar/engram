//! Closed provenance profiles. No input-selected parser fallback or trust grant.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum NativeProfile {
    Fceb11b,
    Aa9aad6,
    App8f16d1b,
    App2271d48,
}

impl NativeProfile {
    pub(crate) const fn revision(self) -> &'static str {
        match self {
            Self::Fceb11b => "fceb11b0879f276d4a7094dfaada74a9c7df1810",
            Self::Aa9aad6 => "aa9aad6a476f25ed869e459bd1fc2b495bc46d0f",
            Self::App8f16d1b => "8f16d1ba6fe126491ec7607e3101cafb6a4f423d",
            Self::App2271d48 => "2271d4846bd3dd2ddcad544d68ef7118fefadfe2",
        }
    }

    pub(crate) const fn verification(self) -> &'static str {
        match self {
            Self::Fceb11b => "homewalk-fceb11b-native-verification/v1",
            Self::Aa9aad6 => "homewalk-aa9aad6-native-verification/v1",
            Self::App8f16d1b => "homewalk-8f16d1b-app-verification/v1",
            Self::App2271d48 => "homewalk-2271d48-app-verification/v1",
        }
    }

    pub(crate) const fn installation(self) -> &'static str {
        match self {
            Self::Fceb11b => "engram.homewalk-native-installation/v1",
            Self::Aa9aad6 => "engram.homewalk-native-installation/v2",
            Self::App8f16d1b => "engram.homewalk-native-installation/v3",
            Self::App2271d48 => "engram.homewalk-native-installation/v4",
        }
    }

    pub(crate) const fn consent_authority(self) -> &'static str {
        match self {
            Self::Fceb11b => "engram.current-consent-authority/v1",
            Self::Aa9aad6 => "engram.current-consent-authority/v2",
            Self::App8f16d1b => "engram.current-consent-authority/v3",
            Self::App2271d48 => "engram.current-consent-authority/v4",
        }
    }
}
