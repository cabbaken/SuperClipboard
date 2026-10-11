//! Event-driven, bounded history sync. File bytes still use explicit transfers.
use crate::lan::{Lan, Peer};
use std::{
    collections::HashMap,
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
    // History generation and wake ticket are separate: completing a network job
    // wakes the worker without falsely scheduling another history exchange.
    state: Mutex<(u64, u64)>,
    ready: Condvar,
}
impl Changes {
    pub fn changed(&self) {
        let mut state = self.state.lock().unwrap();
        state.0 = state.0.wrapping_add(1);
        state.1 = state.1.wrapping_add(1);
        self.ready.notify_all();
    }
    pub fn wake(&self) {
        let mut state = self.state.lock().unwrap();
        state.1 = state.1.wrapping_add(1);
        self.ready.notify_all();
    }
    fn snapshot(&self) -> (u64, u64) {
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

#[derive(Clone, PartialEq)]
struct Job {
    id: String,
    key: String,
    address: String,
    generation: u64,
}
struct Target {
    key: String,
    address: String,
    present: bool,
    seen: Option<u64>,
    flight: Option<Job>,
    failures: u32,
    retry_at: Instant,
}
#[derive(Default)]
struct Schedule {
    targets: HashMap<String, Target>,
}
impl Schedule {
    fn reconcile(
        &mut self,
        peers: &[Peer],
        generation: u64,
        initial: bool,
        startup: bool,
        now: Instant,
    ) {
        for target in self.targets.values_mut() {
            target.present = false;
        }
        for peer in peers {
            let target = self
                .targets
                .entry(peer.id.clone())
                .or_insert_with(|| Target {
                    key: peer.public_key.clone(),
                    address: peer.address.clone(),
                    present: true,
                    seen: if initial && !startup {
                        Some(generation)
                    } else {
                        None
                    },
                    flight: None,
                    failures: 0,
                    retry_at: now,
                });
            target.present = true;
            if target.key != peer.public_key || target.address != peer.address {
                target.key = peer.public_key.clone();
                target.address = peer.address.clone();
                target.seen = None;
                target.failures = 0;
                target.retry_at = now;
            }
        }
        // Keep removed jobs counted until they finish, so remove/re-pair cannot
        // exceed the connection bound or reuse a stale job's acknowledgment.
        self.targets
            .retain(|_, target| target.present || target.flight.is_some());
    }
    fn due(&mut self, generation: u64, now: Instant) -> Vec<Job> {
        let slots =
            MAX_JOBS.saturating_sub(self.targets.values().filter(|t| t.flight.is_some()).count());
        let mut targets: Vec<_> = self
            .targets
            .iter_mut()
            .filter(|(_, t)| {
                t.present && t.flight.is_none() && t.seen != Some(generation) && t.retry_at <= now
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
                    generation,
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
        if !target.present || target.key != job.key || target.address != job.address {
            return;
        }
        match result {
            Ok(()) => {
                target.seen = Some(job.generation);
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
    fn timeout(&self, generation: u64, now: Instant) -> Option<Duration> {
        if self.targets.values().filter(|t| t.flight.is_some()).count() >= MAX_JOBS {
            return None;
        }
        self.targets
            .values()
            .filter(|t| t.present && t.flight.is_none() && t.seen != Some(generation))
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
            let (generation, ticket) = changes.snapshot();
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
                if initial { baseline } else { generation },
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
            for job in schedule.due(generation, now) {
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
                        lan.sync_peer_live(&job.id, alive).map(|_| ())
                    } else {
                        Err("LAN sharing stopped.".into())
                    };
                    completed.lock().unwrap().push((job, result));
                });
            }
            drop(current);
            if alive.load(Ordering::SeqCst) {
                changes.wait(ticket, schedule.timeout(generation, Instant::now()));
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
        }
    }
    #[test]
    fn changes_during_a_job_remain_pending_and_rapid_copies_coalesce() {
        let mut schedule = Schedule::default();
        let now = Instant::now();
        schedule.reconcile(&[peer("a")], 1, true, true, now);
        let job = schedule.due(1, now).remove(0);
        assert!(schedule.due(200, now).is_empty());
        schedule.complete(job, Ok(()), 0, now);
        let job = schedule.due(200, now).remove(0);
        assert_eq!(job.generation, 200);
        schedule.complete(job, Ok(()), 0, now);
        assert!(schedule.due(200, now).is_empty());
        assert!(schedule.timeout(200, now).is_none());
    }
    #[test]
    fn offline_backoff_and_removal_keep_jobs_bounded_and_ignore_stale_success() {
        let mut schedule = Schedule::default();
        let now = Instant::now();
        let peers: Vec<_> = (0..7).map(|id| peer(&id.to_string())).collect();
        schedule.reconcile(&peers, 1, true, true, now);
        let jobs = schedule.due(1, now);
        assert_eq!(jobs.len(), MAX_JOBS);
        assert!(schedule.due(1, now).is_empty());
        let failed = jobs[0].clone();
        schedule.complete(failed.clone(), Err("offline".into()), 0, now);
        assert!(!schedule.due(2, now).iter().any(|j| j.id == failed.id));
        schedule.reconcile(&[], 2, false, true, now);
        let mut replacement = peer(&jobs[1].id);
        replacement.public_key = "new key".into();
        schedule.reconcile(&[replacement], 2, false, true, now);
        schedule.complete(jobs[1].clone(), Ok(()), 0, now);
        let replacement = schedule.due(2, now).remove(0);
        assert_eq!(replacement.key, "new key");
    }
}
