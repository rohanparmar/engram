//! Closed installed applicability. A missing journal never selects personal use.

use super::{
    consent_error, database_time, ArtifactVersion, ConsentUseRequest, CurrentConsentJournal, Error,
    LocalHomewalkContext, NativeImportOwner, Transaction,
};
use crate::homewalk::consent::RetainedConsentCorpus;
use engram_core::homewalk_source_import::SourceImportContract;

pub(super) enum InstalledAccess {
    Participant(Box<CurrentConsentJournal>),
    // Exact fourth-artifact identity from the owner's retained checked installation.
    Personal(ArtifactVersion),
}

#[derive(Clone, Copy)]
pub(super) enum SourceUse<'a> {
    Participant(&'a ConsentUseRequest),
    Personal(&'a LocalHomewalkContext),
}

pub(super) enum PreparedSourceAccess {
    Participant {
        request: ConsentUseRequest,
        corpus: RetainedConsentCorpus,
    },
    Personal,
}

impl PreparedSourceAccess {
    pub(super) fn io_use<'a>(&'a self, context: &'a LocalHomewalkContext) -> SourceUse<'a> {
        match self {
            Self::Participant { request, .. } => SourceUse::Participant(request),
            Self::Personal => SourceUse::Personal(context),
        }
    }
    pub(super) fn corpus_bytes(&self) -> usize {
        match self {
            Self::Participant { corpus, .. } => corpus.exact_bytes().len(),
            Self::Personal => 0,
        }
    }
}

impl NativeImportOwner {
    pub(crate) fn source_import_contract(&self) -> SourceImportContract {
        match self.access {
            InstalledAccess::Participant(_) => SourceImportContract::Participant,
            InstalledAccess::Personal(_) => SourceImportContract::Personal,
        }
    }

    pub(super) fn check_personal_access(
        &self,
        context: &LocalHomewalkContext,
    ) -> Result<(), Error> {
        let InstalledAccess::Personal(reference) = &self.access else {
            return Err(Error::AccessDenied);
        };
        if self
            .installation
            .check_personal_context(context)
            .map_err(|_| Error::AccessDenied)?
            != reference
        {
            return Err(Error::AccessDenied);
        }
        Ok(())
    }

    pub(super) async fn check_source_io(
        &mut self,
        tx: &Transaction<'_>,
        request: SourceUse<'_>,
    ) -> Result<(), Error> {
        match request {
            SourceUse::Participant(request) => self
                .access
                .participant()?
                .check_before_io(request)
                .await
                .map_err(consent_error),
            SourceUse::Personal(context) => {
                self.check_personal_access(context)?;
                self.installation
                    .check_installation_time(database_time(tx).await?)
                    .map_err(|_| Error::AccessDenied)
            }
        }
    }
}

impl InstalledAccess {
    pub(super) fn participant(&mut self) -> Result<&mut CurrentConsentJournal, Error> {
        match self {
            Self::Participant(journal) => Ok(journal),
            Self::Personal(_) => Err(Error::AccessDenied),
        }
    }
}
