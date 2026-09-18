//! Public trusted consumer boundary; wire fixture is independently Python encoded.
use engram_core::demo::{self, gateway_frame::Payload};
use engram_inspector_api::swarm::{driver::FrozenCheckpoint, gateway::GatewayBinding};
use prost::Message;
use uuid::Uuid;
fn id(n: u64) -> Uuid {
    Uuid::parse_str(&format!("01a0b000-0000-7000-8000-{n:012x}")).unwrap()
}
fn fixture() -> (GatewayBinding, demo::GatewayFreeze, demo::GatewayReply) {
    let frame = demo::GatewayFrame::decode(include_bytes!("frozen-frame.pb").as_slice()).unwrap();
    let Some(Payload::Reply(reply)) = frame.payload else {
        panic!("reply fixture")
    };
    (
        GatewayBinding {
            boot_id: id(2),
            scope: demo::Scope {
                tenant_id: id(11).as_bytes().to_vec(),
                site_id: id(12).as_bytes().to_vec(),
                mission_id: id(13).as_bytes().to_vec(),
                run_id: id(3).as_bytes().to_vec(),
                purpose: "swarm-demo".into(),
            },
            run_epoch: 1,
            configuration_sha256: [b'C'; 32],
            dt_numerator: 1,
            dt_denominator: 500,
        },
        demo::GatewayFreeze {
            checkpoint_id: id(4).as_bytes().to_vec(),
            configuration_sha256: vec![b'C'; 32],
            expected_generation: 1,
        },
        reply,
    )
}
#[test]
fn exact_original_freeze_reply_is_consumable_without_new_authority() {
    let (binding, request, reply) = fixture();
    let cut = FrozenCheckpoint::from_reply(&binding, &request, &reply).unwrap();
    assert_eq!(cut.native().original_boot_id, id(2).as_bytes());
    assert_eq!(cut.native().time.as_ref().unwrap().tick, 20130);
    assert_eq!(cut.native().report_cursor, 9);
    assert_eq!(cut.native().reports.len(), 1);
}

#[test]
fn distinct_executions_cannot_claim_the_same_global_report_cursor() {
    let (binding, request, mut reply) = fixture();
    let Some(demo::gateway_reply::Result::FrozenCut(cut)) = &mut reply.result else {
        panic!("fixture")
    };
    cut.reports.push(demo::GatewayExecutionReconciliation {
        execution_id: id(6).as_bytes().to_vec(),
        report_cursor: 9,
        report_sha256: vec![b'S'; 32],
    });
    assert!(FrozenCheckpoint::from_reply(&binding, &request, &reply).is_err());
}

#[test]
fn altered_freeze_identities_clock_and_report_set_refuse() {
    for field in [
        "checkpoint",
        "boot",
        "configuration",
        "cut-hash",
        "clock",
        "run",
        "dt",
        "epoch",
        "report-id",
        "report-cursor",
        "report-hash",
        "duplicate",
        "unsorted",
        "global-cursor",
        "oversize",
    ] {
        let (binding, request, mut reply) = fixture();
        let Some(demo::gateway_reply::Result::FrozenCut(cut)) = &mut reply.result else {
            panic!("fixture")
        };
        match field {
            "checkpoint" => cut.checkpoint_id = id(7).as_bytes().to_vec(),
            "boot" => cut.original_boot_id = id(7).as_bytes().to_vec(),
            "configuration" => cut.configuration_sha256[0] ^= 1,
            "cut-hash" => {
                cut.cut_sha256.pop();
            }
            "clock" => cut.time.as_mut().unwrap().tick += 1,
            "run" => cut.time.as_mut().unwrap().run_id = id(7).as_bytes().to_vec(),
            "dt" => cut.time.as_mut().unwrap().dt_numerator = 0,
            "epoch" => cut.time.as_mut().unwrap().epoch += 1,
            "report-id" => cut.reports[0].execution_id.clear(),
            "report-cursor" => cut.reports[0].report_cursor = 0,
            "report-hash" => cut.reports[0].report_sha256.clear(),
            "duplicate" => cut.reports.push(cut.reports[0].clone()),
            "unsorted" => {
                let mut older = cut.reports[0].clone();
                older.execution_id = id(1).as_bytes().to_vec();
                older.report_cursor = 8;
                cut.reports.push(older);
            }
            "global-cursor" => cut.report_cursor += 1,
            "oversize" => cut.reports = vec![cut.reports[0].clone(); 4097],
            _ => unreachable!(),
        }
        assert!(
            FrozenCheckpoint::from_reply(&binding, &request, &reply).is_err(),
            "{field}"
        );
    }
}

#[test]
fn only_an_empty_report_set_can_have_zero_global_cursor() {
    let (binding, request, mut reply) = fixture();
    let Some(demo::gateway_reply::Result::FrozenCut(cut)) = &mut reply.result else {
        panic!("fixture")
    };
    cut.reports.clear();
    cut.report_cursor = 0;
    assert!(FrozenCheckpoint::from_reply(&binding, &request, &reply).is_ok());
    let Some(demo::gateway_reply::Result::FrozenCut(cut)) = &mut reply.result else {
        unreachable!()
    };
    cut.report_cursor = 1;
    assert!(FrozenCheckpoint::from_reply(&binding, &request, &reply).is_err());
}

#[test]
fn a_cut_without_dispatch_frozen_status_is_refused() {
    let (binding, request, mut reply) = fixture();
    reply.status.as_mut().unwrap().dispatch_fault = false;
    assert!(FrozenCheckpoint::from_reply(&binding, &request, &reply).is_err());
}
