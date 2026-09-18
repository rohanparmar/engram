//! Native terminal evidence capture is independent of canonical admission latency.
use std::collections::BTreeMap;
use std::path::Path;
use std::time::{Duration, Instant};

use engram_hub::mission::{DriverWork, GatewaySession, MissionStore};
use tokio::sync::Mutex;

use super::{
    demo, invalid, required, BootstrapError, Collectors, NativeOdometryCollector, OdometryWindow,
};

const MAX_CUTS: usize = 128;
const STRIDE: u64 = 40;
const VALIDITY: u64 = 50;

#[derive(Default)]
struct Coverage {
    beginning: Option<u64>,
    previous: BTreeMap<super::Uuid, u64>,
}

impl Coverage {
    fn record(&mut self, ticks: BTreeMap<super::Uuid, u64>, dwell: u64) -> bool {
        let Some(first) = ticks.values().min().copied() else {
            return false;
        };
        let last = *ticks.values().max().expect("nonempty measured cut");
        let contiguous = last - first <= VALIDITY
            && self.previous.iter().all(|(robot, before)| {
                ticks
                    .get(robot)
                    .is_some_and(|tick| *tick > *before && tick - before <= VALIDITY)
            });
        if self.beginning.is_none() || !contiguous {
            self.beginning = Some(last);
        }
        self.previous = ticks;
        first
            .checked_sub(self.beginning.unwrap_or(last))
            .is_some_and(|span| span >= dwell)
    }

    fn next(&self) -> Option<u64> {
        self.previous.values().min().copied()?.checked_add(STRIDE)
    }
}

/// Legacy navigation uses the same original-cut schedule as full construction.
/// Durability precedes admission; only the Hub can judge the physical effect.
pub(in super::super) async fn capture_legacy(
    collector: &mut NativeOdometryCollector,
    owner: &Mutex<MissionStore<'static>>,
    work: &DriverWork,
    dwell: u64,
    root: &Path,
    deadline: Instant,
) -> Result<OdometryWindow, BootstrapError> {
    if !(1..=5000).contains(&dwell) || work.participant_robot_ids != [work.robot_id] {
        return Err(invalid("legacy terminal capture scope"));
    }
    if Instant::now() >= deadline {
        return Err(invalid("terminal evidence timeout"));
    }
    let mut coverage = Coverage::default();
    let mut latest = None;
    for _ in 0..MAX_CUTS {
        if let Some(target) = coverage.next() {
            if !collector
                .wait_for_tick(work.execution_id, target, deadline)
                .await?
            {
                break;
            }
        }
        let session = collector
            .capture_one(work.robot_id, work.execution_id)
            .await?;
        let tick = session.observed_tick();
        latest = Some(session);
        if coverage.record(BTreeMap::from([(work.robot_id, tick)]), dwell)
            || Instant::now() >= deadline
        {
            break;
        }
    }
    let session = latest.ok_or(invalid("legacy terminal capture unavailable"))?;
    loop {
        let progressed = {
            let mut store = owner.lock().await;
            NativeOdometryCollector::drain_batch_one(&mut [collector], &mut store, root).await?
        };
        if !progressed {
            break;
        }
        tokio::task::yield_now().await;
    }
    Ok(OdometryWindow {
        session,
        observation_ids: collector.admitted_window(work.robot_id, work.execution_id)?,
    })
}

impl Collectors {
    pub(crate) async fn capture_terminal(
        &mut self,
        work: &DriverWork,
        dwell: u64,
    ) -> Result<GatewaySession, BootstrapError> {
        if !self.construction || self.evidence_limit != 512 || !(1..=5000).contains(&dwell) {
            return Err(invalid("terminal capture scope"));
        }
        let deadline = Instant::now() + Duration::from_mins(1);
        let mut coverage = Coverage::default();
        let mut latest = None;
        for _ in 0..MAX_CUTS {
            if let Some(target) = coverage.next() {
                let primary = self
                    .robots
                    .get(&work.robot_id)
                    .ok_or(invalid("capture primary"))?;
                if !primary[0]
                    .1
                    .wait_for_tick(work.execution_id, target, deadline)
                    .await?
                {
                    break;
                }
            }
            let mut ticks = BTreeMap::new();
            for robot in &work.participant_robot_ids {
                let collectors = self
                    .robots
                    .get_mut(robot)
                    .ok_or(invalid("capture participant"))?;
                let mut batch = collectors.iter_mut().map(|(_, c)| c).collect::<Vec<_>>();
                let session =
                    NativeOdometryCollector::capture_batch(&mut batch, *robot, work.execution_id)
                        .await?;
                ticks.insert(*robot, session.observed_tick());
                latest = Some(session);
            }
            // Coverage only schedules capture; every failed/invalid physical reading is retained.
            // A gap resets the interval without deleting any original sample.
            if coverage.record(ticks, dwell) || Instant::now() >= deadline {
                break;
            }
        }
        latest.ok_or(invalid("terminal capture unavailable"))
    }

    pub(crate) async fn admit_terminal(
        &mut self,
        owner: &Mutex<MissionStore<'static>>,
        work: &DriverWork,
        binding: &demo::SimulationSkillBinding,
        session: GatewaySession,
        root: &Path,
    ) -> Result<OdometryWindow, BootstrapError> {
        loop {
            let mut batch = self
                .robots
                .iter_mut()
                .filter(|(id, _)| work.participant_robot_ids.contains(id))
                .flat_map(|(_, streams)| streams.iter_mut().map(|(_, c)| c))
                .collect::<Vec<_>>();
            let mut store = owner.lock().await;
            let progressed =
                NativeOdometryCollector::drain_batch_one(&mut batch, &mut store, root).await?;
            drop(store);
            if !progressed {
                break;
            }
            tokio::task::yield_now().await;
        }
        let operation = binding
            .request
            .as_ref()
            .and_then(|r| r.operation.as_ref())
            .ok_or(invalid("terminal operation"))?;
        let mut ids = Vec::new();
        for robot in &work.participant_robot_ids {
            for (mode, collector) in &self.robots[robot] {
                if required(*mode, operation, binding, *robot) {
                    ids.extend(collector.admitted_window(*robot, work.execution_id)?);
                }
            }
        }
        if ids.len() > self.evidence_limit {
            return Err(invalid("terminal evidence bound"));
        }
        Ok(OdometryWindow {
            session,
            observation_ids: ids,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    #[test]
    fn paired_cuts_require_real_overlapping_intervals_and_preserve_gap_failure() {
        let a = Uuid::now_v7();
        let b = Uuid::now_v7();
        let mut coverage = Coverage::default();
        for tick in (0..=1000).step_by(40) {
            assert!(!coverage.record(BTreeMap::from([(a, tick), (b, tick + 10)]), 1000));
        }
        assert!(coverage.record(BTreeMap::from([(a, 1040), (b, 1050)]), 1000));
        assert!(!coverage.record(BTreeMap::from([(a, 1100), (b, 1110)]), 1000));
        assert_eq!(coverage.next(), Some(1140));
        // Non-overlapping peer cuts cannot establish even the shortest dwell.
        assert!(!coverage.record(BTreeMap::from([(a, 1140), (b, 1200)]), 1));
    }

    #[test]
    fn maximum_frozen_dwell_fits_bounded_pair_without_extending_validity() {
        let a = Uuid::now_v7();
        let b = Uuid::now_v7();
        let mut coverage = Coverage::default();
        let mut covered = false;
        for index in 0..MAX_CUTS {
            let tick = u64::try_from(index).unwrap() * STRIDE;
            covered = coverage.record(BTreeMap::from([(a, tick), (b, tick + 10)]), 5000);
            if covered {
                break;
            }
        }
        assert!(covered);
        // Repeated actual gaps exhaust the same count with no coverage claim.
        let mut coverage = Coverage::default();
        for index in 0..MAX_CUTS {
            let tick = u64::try_from(index).unwrap() * 60;
            assert!(!coverage.record(BTreeMap::from([(a, tick), (b, tick + 10)]), 1000));
        }
    }
}
