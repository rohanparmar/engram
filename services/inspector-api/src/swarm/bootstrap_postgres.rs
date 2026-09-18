//! Idempotent provisioning through the existing `PostgreSQL` owners.
use super::{hex, id, invalid, BootstrapError, G1BootstrapCandidate};
use engram_core::{
    demo, event::EventSchemaRegistration, source_admission::SourceAdmissionPolicySnapshot,
};
use engram_hub::{
    append::TrustedEventScope,
    mission::{AuthenticatedActor, MissionStore, OwnerConfiguration, RetainedMissionSetup},
    robots::{RegistrationReceipt, RobotRegistry},
};
use tokio_postgres::{Client, Transaction};
use uuid::Uuid;

/// Exact committed receipts, together with the existing authoritative owner.
/// Source admission remains local-development-only. Provisioning activates no
/// Cedar policy; a reopened mission may have separately approved policy history.
pub struct ProvisionedMission<'registry> {
    pub store: MissionStore<'registry>,
    pub registrations: Vec<RegistrationReceipt>,
    pub created: demo::IntentReceipt,
    pub configured: demo::IntentReceipt,
}

impl G1BootstrapCandidate {
    /// Reopen only the exact retained setup at its current authority generation.
    /// This read never creates missing mission, profile or manifest state.
    ///
    /// # Errors
    /// Missing or changed setup and stale authority fail closed.
    pub async fn reopen<'registry>(
        &self,
        database_url: &str,
        registry: &'registry [EventSchemaRegistration<'registry>],
        generation: u64,
        require_policy: bool,
    ) -> Result<MissionStore<'registry>, BootstrapError> {
        let now = chrono::Utc::now();
        if !self
            .validity
            .valid_at(now.timestamp(), now.timestamp_subsec_nanos())
        {
            return Err(invalid("current key validity"));
        }
        let scope = &self.definition.scope;
        let mut store = MissionStore::reopen_local_candidate(
            database_url,
            OwnerConfiguration {
                tenant_id: scope.tenant_id,
                site_id: scope.site_id,
                purpose: scope.purpose.clone(),
                source_actor_id: self.source_actor_id,
                operator_actor_id: self.definition.operator_actor_id,
            },
            registry,
            SourceAdmissionPolicySnapshot::compile(self.source_policy.exact_bytes().into())
                .map_err(|_| invalid("source policy"))?,
            self.signing_key.clone(),
            self.validity,
        )
        .await?;
        let actor = AuthenticatedActor::from_authenticated_session(
            scope.tenant_id,
            scope.site_id,
            scope.purpose.clone(),
            self.definition.operator_actor_id,
            demo::ProcessRole::Operator,
            generation,
        )?;
        store
            .check_retained_setup(
                &actor,
                &RetainedMissionSetup {
                    definition: &self.definition,
                    profile: &self.profile,
                    catalogue: self.planning.as_ref().map(|(catalogue, _)| catalogue),
                    policy: require_policy.then_some(&self.policy),
                    creation_key: &format!("g1-create.{}", hex(&self.candidate_sha256())),
                },
            )
            .await?;
        Ok(store)
    }

    /// Provision a dedicated site from retained input, or replay its exact setup.
    /// `setup` is an explicitly trusted local database provisioning connection;
    /// `database_url` is the ordinary app connection for existing scoped owners.
    /// This calls no policy activation, assignment, grant or dispatch method.
    ///
    /// Existing owners commit separately. A failure may leave earlier exact
    /// receipts durable; retry this same candidate to finish, never regenerate
    /// identities. No global setup atomicity or released authority is implied.
    ///
    /// # Errors
    /// Refuses conflicting existing scope, source policy or manifest material,
    /// expired owner keys, failed source admission and database errors.
    pub async fn provision<'registry>(
        &self,
        setup: &mut Client,
        database_url: &str,
        registry: &'registry [EventSchemaRegistration<'registry>],
    ) -> Result<ProvisionedMission<'registry>, BootstrapError> {
        let now = chrono::Utc::now();
        if !self
            .validity
            .valid_at(now.timestamp(), now.timestamp_subsec_nanos())
        {
            return Err(invalid("current key validity"));
        }
        self.provision_scope(setup).await?;
        let scope = &self.definition.scope;
        let mut store = MissionStore::open_local_candidate(
            database_url,
            OwnerConfiguration {
                tenant_id: scope.tenant_id,
                site_id: scope.site_id,
                purpose: scope.purpose.clone(),
                source_actor_id: self.source_actor_id,
                operator_actor_id: self.definition.operator_actor_id,
            },
            registry,
            SourceAdmissionPolicySnapshot::compile(self.source_policy.exact_bytes().into())
                .map_err(|_| invalid("source policy"))?,
            self.signing_key.clone(),
            self.validity,
        )
        .await?;
        // Bind complete public candidate identity through the existing admitted
        // operation before any initial manifest activation. A changed retry
        // cannot leave a conflicting native/configuration tuple half-installed.
        let operator = AuthenticatedActor::from_authenticated_session(
            scope.tenant_id,
            scope.site_id,
            scope.purpose.clone(),
            self.definition.operator_actor_id,
            demo::ProcessRole::Operator,
            1,
        )?;
        let identity = hex(&self.candidate_sha256());
        let created = store
            .create(
                &operator,
                &self.definition,
                &format!("g1-create.{identity}"),
            )
            .await?;
        let mut registrations = Vec::new();
        for (manifest, _) in &self.manifests {
            let robot = Uuid::from_bytes(manifest.identity().robot_id().into_bytes());
            let trusted = TrustedEventScope::new(
                scope.tenant_id,
                scope.site_id,
                self.source_actor_id,
                robot,
                &scope.purpose,
            )
            .map_err(|_| invalid("registration scope"))?;
            let receipt = RobotRegistry::open_local_candidate(database_url, trusted)?
                .register_initial_manifest(manifest)
                .await?;
            if receipt.active.activation_generation != 1
                || receipt.active.robot_id != robot
                || receipt.active.manifest_version != manifest.identity().manifest_version()
                || &receipt.active.manifest_storage_sha256 != manifest.identity().storage_digest()
            {
                return Err(invalid("initial manifest receipt"));
            }
            registrations.push(receipt);
        }
        let configured = store
            .configure_execution(
                &operator,
                scope.mission_id,
                &self.profile,
                &format!("g1-profile.{identity}"),
            )
            .await?;
        if let Some((catalogue, _nominal)) = &self.planning {
            store
                .freeze_catalogue(
                    &operator,
                    scope.mission_id,
                    catalogue,
                    &format!("installed-catalogue.{identity}"),
                )
                .await?;
        }
        Ok(ProvisionedMission {
            store,
            registrations,
            created,
            configured,
        })
    }

    async fn provision_scope(&self, client: &mut Client) -> Result<(), BootstrapError> {
        let s = &self.definition.scope;
        let tx = client.transaction().await?;
        // Existing source authority is only inspected here; its owner remains
        // responsible for exact admission and append-once insertion below.
        if let Some(row)=tx.query_opt("SELECT exact_policy FROM engram.site_event_local_policy WHERE tenant_id=$1 AND site_id=$2",&[&s.tenant_id,&s.site_id]).await? {
            if row.get::<_,Vec<u8>>(0) != self.source_policy.exact_bytes() {
                return Err(invalid("existing source policy"));
            }
        }
        let name = format!("Swarm local candidate {}", s.mission_id);
        tx.execute("INSERT INTO engram.tenants(tenant_id,display_name) VALUES($1,$2) ON CONFLICT DO NOTHING",&[&s.tenant_id,&name]).await?;
        let matches:bool=tx.query_one("SELECT status='ACTIVE' AND display_name=$2 FROM engram.tenants WHERE tenant_id=$1 FOR UPDATE",&[&s.tenant_id,&name]).await?.get(0);
        if !matches {
            return Err(invalid("existing tenant"));
        }
        tx.execute("INSERT INTO engram.sites(tenant_id,site_id,display_name,purpose_scope) VALUES($1,$2,$3,ARRAY[$4]) ON CONFLICT DO NOTHING",&[&s.tenant_id,&s.site_id,&name,&s.purpose]).await?;
        let matches:bool=tx.query_one("SELECT tenant_id=$1 AND display_name=$3 AND purpose_scope=ARRAY[$4] AND retired_at IS NULL FROM engram.sites WHERE site_id=$2 FOR UPDATE",&[&s.tenant_id,&s.site_id,&name,&s.purpose]).await?.get(0);
        if !matches {
            return Err(invalid("existing site"));
        }
        for (actor, kind) in [
            (self.definition.operator_actor_id, "HUMAN"),
            (self.definition.supervisor_actor_id, "SERVICE"),
            (self.source_actor_id, "ADAPTER"),
            (id(&self.profile.driver_actor_id)?, "ADAPTER"),
            (id(&self.profile.verifier_actor_id)?, "SERVICE"),
        ] {
            self.provision_actor(&tx, actor, kind).await?;
        }
        for robot in &self.profile.workers {
            for (actor, kind) in [
                (id(&robot.robot_id)?, "ROBOT"),
                (id(&robot.actor_id)?, "SERVICE"),
                (id(&robot.sensor_actor_id)?, "ADAPTER"),
            ] {
                self.provision_actor(&tx, actor, kind).await?;
            }
        }
        tx.commit().await?;
        Ok(())
    }

    async fn provision_actor(
        &self,
        tx: &Transaction<'_>,
        actor: Uuid,
        kind: &str,
    ) -> Result<(), BootstrapError> {
        let s = &self.definition.scope;
        tx.execute("INSERT INTO engram.actors(tenant_id,site_id,actor_id,actor_type,purpose_scope) VALUES($1,$2,$3,$4,ARRAY[$5]) ON CONFLICT DO NOTHING",&[&s.tenant_id,&s.site_id,&actor,&kind,&s.purpose]).await?;
        let matches:bool=tx.query_one("SELECT tenant_id=$1 AND site_id=$2 AND actor_type=$4 AND purpose_scope=ARRAY[$5] AND display_name IS NULL AND metadata='{}'::jsonb FROM engram.actors WHERE actor_id=$3 FOR UPDATE",&[&s.tenant_id,&s.site_id,&actor,&kind,&s.purpose]).await?.get(0);
        if !matches {
            return Err(invalid("existing actor"));
        }
        Ok(())
    }
}
