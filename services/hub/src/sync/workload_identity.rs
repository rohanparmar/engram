//! mTLS workload-identity authorization for the synchronization transport.

use std::time::SystemTime;

use engram_identity::{CertificateWorkloadAuthorizer, RobotWorkloadScope, WorkloadIdentityError};
use tonic::transport::server::{TcpConnectInfo, TlsConnectInfo};
use tonic::Status;

use crate::grpc::sync::{
    ExactSyncMessage, RawSyncHandler, RawSyncHandlerFuture, RawSyncStreamContext,
    RawSyncStreamHandler,
};

/// Authentication boundary placed in front of any exact-wire sync handler.
#[derive(Clone, Debug)]
pub struct AuthenticatedSyncHandler<H> {
    inner: H,
    authorizer: CertificateWorkloadAuthorizer,
    expected_scope: RobotWorkloadScope,
}

impl<H> AuthenticatedSyncHandler<H> {
    #[must_use]
    pub const fn new(
        inner: H,
        authorizer: CertificateWorkloadAuthorizer,
        expected_scope: RobotWorkloadScope,
    ) -> Self {
        Self {
            inner,
            authorizer,
            expected_scope,
        }
    }
}

impl<H: RawSyncHandler> RawSyncHandler for AuthenticatedSyncHandler<H> {
    type StreamHandler = AuthenticatedSyncStream<H::StreamHandler>;

    fn open_stream(&self, mut context: RawSyncStreamContext) -> Self::StreamHandler {
        let denial = authorize_context(
            context.extensions(),
            &self.authorizer,
            self.expected_scope,
            SystemTime::now(),
        )
        .err();
        if denial.is_none() {
            context.mark_workload_authenticated();
        }
        let inner = denial.is_none().then(|| self.inner.open_stream(context));
        AuthenticatedSyncStream { inner, denial }
    }
}

/// One stream that either delegates after authorization or remains denied.
pub struct AuthenticatedSyncStream<S> {
    inner: Option<S>,
    denial: Option<AuthorizationDenial>,
}

impl<S: RawSyncStreamHandler> RawSyncStreamHandler for AuthenticatedSyncStream<S> {
    fn handle(&mut self, message: ExactSyncMessage) -> RawSyncHandlerFuture<'_> {
        if let Some(inner) = self.inner.as_mut() {
            return inner.handle(message);
        }
        let status = self
            .denial
            .unwrap_or(AuthorizationDenial::IdentityDenied)
            .status();
        Box::pin(std::future::ready(Err(status)))
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum AuthorizationDenial {
    MissingCertificate,
    IdentityDenied,
}

impl AuthorizationDenial {
    fn status(self) -> Status {
        match self {
            Self::MissingCertificate => Status::unauthenticated("client certificate required"),
            Self::IdentityDenied => Status::permission_denied("workload identity denied"),
        }
    }
}

/// Apply the same workload identity scope to unary gRPC calls.
pub fn workload_interceptor(
    authorizer: CertificateWorkloadAuthorizer,
    scope: RobotWorkloadScope,
) -> impl FnMut(tonic::Request<()>) -> Result<tonic::Request<()>, Status> + Clone {
    move |request| {
        authorize_context(request.extensions(), &authorizer, scope, SystemTime::now())
            .map_err(AuthorizationDenial::status)?;
        Ok(request)
    }
}

fn authorize_context(
    extensions: &tonic::codegen::http::Extensions,
    authorizer: &CertificateWorkloadAuthorizer,
    expected_scope: RobotWorkloadScope,
    now: SystemTime,
) -> Result<(), AuthorizationDenial> {
    let connect_info = extensions
        .get::<TlsConnectInfo<TcpConnectInfo>>()
        .ok_or(AuthorizationDenial::MissingCertificate)?;
    let certificates = connect_info
        .peer_certs()
        .ok_or(AuthorizationDenial::MissingCertificate)?;
    let leaf = certificates
        .first()
        .ok_or(AuthorizationDenial::MissingCertificate)?;
    authorizer
        .authorize_leaf_der(leaf.as_ref(), expected_scope, now)
        .map(|_| ())
        .map_err(map_identity_error)
}

fn map_identity_error(_error: WorkloadIdentityError) -> AuthorizationDenial {
    AuthorizationDenial::IdentityDenied
}
