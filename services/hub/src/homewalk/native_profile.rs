//! Closed provenance profiles. No input-selected parser fallback or trust grant.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum NativeProfile {
    Fceb11b,
    Aa9aad6,
    App8f16d1b,
    App2271d48,
    Personal3def75f,
    PersonalB830c82,
}

impl NativeProfile {
    pub(crate) const fn revision(self) -> &'static str {
        match self {
            Self::Fceb11b => "fceb11b0879f276d4a7094dfaada74a9c7df1810",
            Self::Aa9aad6 => "aa9aad6a476f25ed869e459bd1fc2b495bc46d0f",
            Self::App8f16d1b => "8f16d1ba6fe126491ec7607e3101cafb6a4f423d",
            Self::App2271d48 => "2271d4846bd3dd2ddcad544d68ef7118fefadfe2",
            Self::Personal3def75f => "3def75fba38da3eb7006c2d34ff1dc32da73018e",
            Self::PersonalB830c82 => "b830c82f0c329e7ca0c84efc737ae5a42aad641d",
        }
    }

    pub(crate) const fn verification(self) -> &'static str {
        match self {
            Self::Fceb11b => "homewalk-fceb11b-native-verification/v1",
            Self::Aa9aad6 => "homewalk-aa9aad6-native-verification/v1",
            Self::App8f16d1b => "homewalk-8f16d1b-app-verification/v1",
            Self::App2271d48 => "homewalk-2271d48-app-verification/v1",
            Self::Personal3def75f => "homewalk-3def75f-personal-verification/v1",
            Self::PersonalB830c82 => "homewalk-b830c82-personal-verification/v1",
        }
    }

    pub(crate) const fn installation(self) -> &'static str {
        match self {
            Self::Fceb11b => "engram.homewalk-native-installation/v1",
            Self::Aa9aad6 => "engram.homewalk-native-installation/v2",
            Self::App8f16d1b => "engram.homewalk-native-installation/v3",
            Self::App2271d48 => "engram.homewalk-native-installation/v4",
            Self::Personal3def75f => "engram.homewalk-native-installation/v5",
            Self::PersonalB830c82 => "engram.homewalk-native-installation/v6",
        }
    }

    pub(crate) const fn consent_authority(self) -> Option<&'static str> {
        match self {
            Self::Fceb11b => Some("engram.current-consent-authority/v1"),
            Self::Aa9aad6 => Some("engram.current-consent-authority/v2"),
            Self::App8f16d1b => Some("engram.current-consent-authority/v3"),
            Self::App2271d48 => Some("engram.current-consent-authority/v4"),
            Self::Personal3def75f | Self::PersonalB830c82 => None,
        }
    }

    pub(crate) const fn is_personal(self) -> bool {
        matches!(self, Self::Personal3def75f | Self::PersonalB830c82)
    }
}
