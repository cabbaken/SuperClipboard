//! Event-driven, bounded history and pairing-group sync. Files remain on demand.
use crate::lan::{Lan, Peer};
use std::{
    collections::{HashMap, HashSet},
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering},
        Arc, Condvar, Mutex, Weak,
    },
    thread,
    time::{Duration, Instant},
};

pub(crate) const BUSY: &str = "Another sync or transfer is running. Try again shortly.";
const MAX_JOBS: usize = 4;

struct Permit {
    jobs: Arc<AtomicUsize>,
    changes: Arc<Changes>,
}
impl Permit {
    fn take(jobs: Arc<AtomicUsize>, changes: Arc<Changes>) -> Option<Self> {
        let mut count = jobs.load(Ordering::SeqCst);
        loop {
            if count >= MAX_JOBS {
                return None;
            }
            match jobs.compare_exchange_weak(count, count + 1, Ordering::SeqCst, Ordering::SeqCst) {
                Ok(_) => return Some(Self { jobs, changes }),
                Err(actual) => count = actual,
            }
        }
    }
}
impl Drop for Permit {
    fn drop(&mut self) {
        self.jobs.fetch_sub(1, Ordering::SeqCst);
        self.changes.wake();
    }
}

#[derive(Default)]
pub(crate) struct Changes {
    // Group metadata can change without sharing retained history. Completing a
    // network job wakes the worker without scheduling another exchange.
    state: Mutex<(Generations, u64)>,
    ready: Condvar,
}
impl Changes {
    pub fn changed(&self) {
        let mut state = self.state.lock().unwrap();
        state.0.history = state.0.history.wrapping_add(1);
        state.1 = state.1.wrapping_add(1);
        self.ready.notify_all();
    }
    pub fn group_changed(&self) {
        let mut state = self.state.lock().unwrap();
        state.0.group = state.0.group.wrapping_add(1);
        state.1 = state.1.wrapping_add(1);
        self.ready.notify_all();
    }
    pub fn wake(&self) {
        let mut state = self.state.lock().unwrap();
        state.1 = state.1.wrapping_add(1);
        self.ready.notify_all();
    }
    fn snapshot(&self) -> (Generations, u64) {
        *self.state.lock().unwrap()
    }
    fn wait(&self, ticket: u64, timeout: Option<Duration>) {
        let state = self.state.lock().unwrap();
        if state.1 != ticket {
            return;
        }
        match timeout {
            Some(timeout) => {
                drop(
                    self.ready
                        .wait_timeout_while(state, timeout, |s| s.1 == ticket)
                        .unwrap(),
                );
            }
            None => {
                drop(self.ready.wait_while(state, |s| s.1 == ticket).unwrap());
            }
        }
    }
}

#[derive(Clone, Copy, Default, Debug, PartialEq)]
struct Generations {
    history: u64,
    group: u64,
}

#[derive(Clone, PartialEq)]
struct Job {
    id: String,
    key: String,
    address: String,
    target_revision: u64,
    generations: Generations,
    groups_only: bool,
}
struct Target {
    key: String,
    address: String,
    revision: u64,
    present: bool,
    seen_history: Option<u64>,
    seen_group: Option<u64>,
    flight: Option<Job>,
    failures: u32,
    retry_at: Instant,
}
impl Target {
    fn pending(&self, generations: Generations) -> bool {
        self.seen_history != Some(generations.history) || self.seen_group != Some(generations.group)
    }
}
#[derive(Default)]
struct Schedule {
    targets: HashMap<String, Target>,
}
impl Schedule {
    fn reconcile(
        &mut self,
        peers: &[Peer],
        generations: Generations,
        initial: bool,
        startup: bool,
        now: Instant,
    ) {
        let present: HashSet<_> = peers.iter().map(|peer| peer.id.as_str()).collect();
        for (id, target) in self.targets.iter_mut() {
            if !present.contains(id.as_str()) {
                target.present = false;
            }
        }
        for peer in peers {
            let target = self
                .targets
                .entry(peer.id.clone())
                .or_insert_with(|| Target {
                    key: peer.public_key.clone(),
                    address: peer.address.clone(),
                    revision: 0,
                    present: true,
                    seen_history: if initial && !startup {
                        Some(generations.history)
                    } else {
                        None
                    },
                    seen_group: None,
                    flight: None,
                    failures: 0,
                    retry_at: now,
                });
            if !target.present || target.key != peer.public_key || target.address != peer.address {
                target.key = peer.public_key.clone();
                target.address = peer.address.clone();
                target.revision = target.revision.wrapping_add(1);
                target.seen_history = None;
                target.seen_group = None;
                target.failures = 0;
                target.retry_at = now;
            }
            target.present = true;
        }
        // Keep removed jobs counted until they finish, so remove/re-pair cannot
        // exceed the connection bound or reuse a stale job's acknowledgment.
        self.targets
            .retain(|_, target| target.present || target.flight.is_some());
    }
    fn due(&mut self, generations: Generations, now: Instant) -> Vec<Job> {
        let slots =
            MAX_JOBS.saturating_sub(self.targets.values().filter(|t| t.flight.is_some()).count());
        let mut targets: Vec<_> = self
            .targets
            .iter_mut()
            .filter(|(_, t)| {
                t.present && t.flight.is_none() && t.pending(generations) && t.retry_at <= now
            })
            .collect();
        targets.sort_by_key(|(_, target)| target.retry_at);
        targets
            .into_iter()
            .take(slots)
            .map(|(id, target)| {
                let job = Job {
                    id: id.clone(),
                    key: target.key.clone(),
                    address: target.address.clone(),
                    target_revision: target.revision,
                    generations,
                    groups_only: target.seen_history == Some(generations.history),
                };
                target.flight = Some(job.clone());
                job
            })
            .collect()
    }
    fn complete(&mut self, job: Job, result: Result<(), String>, jitter: u64, now: Instant) {
        let Some(target) = self.targets.get_mut(&job.id) else {
            return;
        };
        if target.flight.as_ref() != Some(&job) {
            return;
        }
        target.flight = None;
        if !target.present
            || target.revision != job.target_revision
            || target.key != job.key
            || target.address != job.address
        {
            return;
        }
        match result {
            Ok(()) => {
                if !job.groups_only {
                    target.seen_history = Some(job.generations.history);
                }
                target.seen_group = Some(job.generations.group);
                target.failures = 0;
                target.retry_at = now;
            }
            Err(error) if error == BUSY => {
                target.retry_at = now + Duration::from_millis(200 + jitter);
            }
            Err(_) => {
                let delay = (500_u64 << target.failures.min(6)).min(30_000);
                target.failures = target.failures.saturating_add(1);
                target.retry_at = now + Duration::from_millis(delay + jitter);
            }
        }
    }
    fn timeout(&self, generations: Generations, now: Instant) -> Option<Duration> {
        if self.targets.values().filter(|t| t.flight.is_some()).count() >= MAX_JOBS {
            return None;
        }
        self.targets
            .values()
            .filter(|t| t.present && t.flight.is_none() && t.pending(generations))
            .map(|t| t.retry_at.saturating_duration_since(now))
            .min()
    }
}

pub(crate) fn start(
    lan: Weak<Lan>,
    changes: Arc<Changes>,
    alive: Arc<AtomicBool>,
    jobs: Arc<AtomicUsize>,
    startup: bool,
) {
    let baseline = changes.snapshot().0;
    thread::spawn(move || {
        let completed = Arc::new(Mutex::new(Vec::new()));
        let mut schedule = Schedule::default();
        let mut initial = true;
        while alive.load(Ordering::SeqCst) {
            let (generations, ticket) = changes.snapshot();
            let Some(current) = lan.upgrade() else {
                break;
            };
            let now = Instant::now();
            let peers = match current.peers() {
                Ok(peers) => peers,
                Err(error) => {
                    current.report_error(error);
                    break;
                }
            };
            schedule.reconcile(
                &peers,
                if initial { baseline } else { generations },
                initial,
                startup,
                now,
            );
            initial = false;
            let jitter = current
                .store
                .device
                .bytes()
                .fold(0_u64, |sum, byte| sum + u64::from(byte))
                % 200;
            for (job, result) in completed.lock().unwrap().drain(..) {
                schedule.complete(job, result, jitter, now);
            }
            for job in schedule.due(generations, now) {
                let Some(permit) = Permit::take(jobs.clone(), changes.clone()) else {
                    schedule.complete(job, Err(BUSY.into()), jitter, now);
                    continue;
                };
                let lan = lan.clone();
                let alive = alive.clone();
                let completed = completed.clone();
                thread::spawn(move || {
                    let _permit = permit;
                    let result = if !alive.load(Ordering::SeqCst) {
                        Err("LAN sharing stopped.".into())
                    } else if let Some(lan) = lan.upgrade() {
                        if job.groups_only {
                            lan.sync_peer_groups_live(&job.id, alive).map(|_| ())
                        } else {
                            lan.sync_peer_live(&job.id, alive).map(|_| ())
                        }
                    } else {
                        Err("LAN sharing stopped.".into())
                    };
                    completed.lock().unwrap().push((job, result));
                });
            }
            drop(current);
            if alive.load(Ordering::SeqCst) {
                changes.wait(ticket, schedule.timeout(generations, Instant::now()));
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    fn peer(id: &str) -> Peer {
        Peer {
            id: id.into(),
            name: id.into(),
            address: "127.0.0.1:45877".into(),
            public_key: "key".into(),
            last_sync: None,
            error: String::new(),
            introduced_by: None,
        }
    }
    fn generations(history: u64, group: u64) -> Generations {
        Generations { history, group }
    }
    #[test]
    fn history_group_and_wake_generations_are_independent() {
        let changes = Changes::default();
        changes.group_changed();
        assert_eq!(changes.snapshot(), (generations(0, 1), 1));
        changes.wake();
        assert_eq!(changes.snapshot(), (generations(0, 1), 2));
        changes.changed();
        assert_eq!(changes.snapshot(), (generations(1, 1), 3));
    }
    #[test]
    fn startup_without_history_discovers_group_and_new_peers_get_full_catch_up() {
        let mut schedule = Schedule::default();
        let now = Instant::now();
        let current = generations(8, 3);
        schedule.reconcile(&[peer("a")], current, true, false, now);
        let job = schedule.due(current, now).remove(0);
        assert!(job.groups_only);
        schedule.complete(job, Ok(()), 0, now);
        assert!(schedule.due(current, now).is_empty());
        assert!(schedule.timeout(current, now).is_none());

        schedule.reconcile(&[peer("a"), peer("b")], current, false, false, now);
        let job = schedule.due(current, now).remove(0);
        assert_eq!(job.id, "b");
        assert!(!job.groups_only);
    }
    #[test]
    fn metadata_only_jobs_do_not_acknowledge_history_arriving_during_the_flight() {
        let mut schedule = Schedule::default();
        let now = Instant::now();
        schedule.reconcile(&[peer("a")], generations(7, 1), true, true, now);
        let initial = schedule.due(generations(7, 1), now).remove(0);
        assert!(!initial.groups_only);
        schedule.complete(initial, Ok(()), 0, now);

        let metadata = schedule.due(generations(7, 2), now).remove(0);
        assert!(metadata.groups_only);
        assert_eq!(metadata.generations, generations(7, 2));
        assert!(schedule.due(generations(8, 3), now).is_empty());
        schedule.complete(metadata, Ok(()), 0, now);
        let history = schedule.due(generations(8, 3), now).remove(0);
        assert!(!history.groups_only);
        assert_eq!(history.generations, generations(8, 3));
        schedule.complete(history, Ok(()), 0, now);
        assert!(schedule.due(generations(8, 3), now).is_empty());

        let metadata = schedule.due(generations(8, 4), now).remove(0);
        assert!(metadata.groups_only);
        schedule.complete(metadata, Ok(()), 0, now);
        assert!(schedule.due(generations(8, 4), now).is_empty());
        assert!(schedule.timeout(generations(8, 4), now).is_none());
    }
    #[test]
    fn changes_during_a_job_remain_pending_and_rapid_copies_coalesce() {
        let mut schedule = Schedule::default();
        let now = Instant::now();
        schedule.reconcile(&[peer("a")], generations(1, 0), true, true, now);
        let job = schedule.due(generations(1, 0), now).remove(0);
        assert!(schedule.due(generations(200, 0), now).is_empty());
        schedule.complete(job, Ok(()), 0, now);
        let job = schedule.due(generations(200, 0), now).remove(0);
        assert_eq!(job.generations.history, 200);
        schedule.complete(job, Ok(()), 0, now);
        assert!(schedule.due(generations(200, 0), now).is_empty());
        assert!(schedule.timeout(generations(200, 0), now).is_none());
    }
    #[test]
    fn offline_backoff_and_removal_keep_jobs_bounded_and_ignore_stale_success() {
        let mut schedule = Schedule::default();
        let now = Instant::now();
        let peers: Vec<_> = (0..7).map(|id| peer(&id.to_string())).collect();
        schedule.reconcile(&peers, generations(1, 0), true, true, now);
        let jobs = schedule.due(generations(1, 0), now);
        assert_eq!(jobs.len(), MAX_JOBS);
        assert!(schedule.due(generations(1, 0), now).is_empty());
        let failed = jobs[0].clone();
        schedule.complete(failed.clone(), Err("offline".into()), 0, now);
        assert!(!schedule
            .due(generations(2, 0), now)
            .iter()
            .any(|j| j.id == failed.id));
        schedule.reconcile(&[], generations(2, 0), false, true, now);
        let mut replacement = peer(&jobs[1].id);
        replacement.public_key = "new key".into();
        schedule.reconcile(&[replacement], generations(2, 0), false, true, now);
        schedule.complete(jobs[1].clone(), Ok(()), 0, now);
        let replacement = schedule.due(generations(2, 0), now).remove(0);
        assert_eq!(replacement.key, "new key");
    }
    #[test]
    fn corrected_address_ignores_stale_group_success_and_retries_full_history() {
        let mut schedule = Schedule::default();
        let now = Instant::now();
        let current = generations(9, 4);
        schedule.reconcile(&[peer("a")], current, true, false, now);
        let stale = schedule.due(current, now).remove(0);
        assert!(stale.groups_only);
        let mut corrected = peer("a");
        corrected.address = "127.0.0.1:45879".into();
        schedule.reconcile(&[corrected.clone()], current, false, false, now);
        schedule.complete(stale, Ok(()), 0, now);
        let retry = schedule.due(current, now).remove(0);
        assert_eq!(retry.address, corrected.address);
        assert!(!retry.groups_only);
        schedule.complete(retry, Ok(()), 0, now);
        assert!(schedule.due(current, now).is_empty());
    }
    #[test]
    fn reapproval_with_the_same_key_and_address_cannot_reuse_an_old_acknowledgment() {
        let mut schedule = Schedule::default();
        let now = Instant::now();
        let current = generations(9, 4);
        schedule.reconcile(&[peer("a")], current, true, true, now);
        let stale = schedule.due(current, now).remove(0);
        schedule.reconcile(&[], generations(9, 5), false, true, now);
        schedule.reconcile(&[peer("a")], generations(9, 6), false, true, now);
        assert!(schedule.due(generations(9, 6), now).is_empty());
        schedule.complete(stale, Ok(()), 0, now);
        let retry = schedule.due(generations(9, 6), now).remove(0);
        assert!(!retry.groups_only);
        assert_eq!(retry.generations, generations(9, 6));
    }
}
