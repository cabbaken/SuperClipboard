use std::{
    sync::{Arc, Condvar, Mutex},
    thread,
    time::{Duration, Instant},
};

#[derive(Default)]
struct State {
    generation: u64,
    deadline: Option<Instant>,
    stopped: bool,
}

/// Runs a callback once after a window has stayed hidden for the configured idle duration.
/// Reopening cancels any pending timer without spawning additional threads.
pub struct IdleReclaim {
    delay: Duration,
    inner: Arc<(Mutex<State>, Condvar)>,
}

impl IdleReclaim {
    pub fn new<F>(delay: Duration, mut on_reclaim: F) -> Self
    where
        F: FnMut() + Send + 'static,
    {
        let inner = Arc::new((Mutex::new(State::default()), Condvar::new()));
        let worker = inner.clone();
        thread::spawn(move || {
            let (lock, condvar) = &*worker;
            let mut state = match lock.lock() {
                Ok(guard) => guard,
                Err(_) => return,
            };
            loop {
                if state.stopped {
                    return;
                }
                let Some(deadline) = state.deadline else {
                    state = match condvar.wait(state) {
                        Ok(guard) => guard,
                        Err(_) => return,
                    };
                    continue;
                };
                let now = Instant::now();
                if now < deadline {
                    let wait = deadline.saturating_duration_since(now);
                    state = match condvar.wait_timeout(state, wait) {
                        Ok((guard, _)) => guard,
                        Err(_) => return,
                    };
                    continue;
                }
                let expected = state.generation;
                state.deadline = None;
                drop(state);
                on_reclaim();
                state = match lock.lock() {
                    Ok(guard) => guard,
                    Err(_) => return,
                };
                if state.generation == expected && state.deadline.is_some() {
                    // Rescheduled while callback ran; loop will handle it.
                }
            }
        });
        Self { delay, inner }
    }

    pub fn cancel(&self) {
        if let Ok(mut state) = self.inner.0.lock() {
            state.generation = state.generation.wrapping_add(1);
            state.deadline = None;
            self.inner.1.notify_one();
        }
    }

    pub fn schedule(&self) {
        if let Ok(mut state) = self.inner.0.lock() {
            state.generation = state.generation.wrapping_add(1);
            state.deadline = Some(Instant::now() + self.delay);
            self.inner.1.notify_one();
        }
    }
}

impl Drop for IdleReclaim {
    fn drop(&mut self) {
        if let Ok(mut state) = self.inner.0.lock() {
            state.stopped = true;
            state.deadline = None;
            self.inner.1.notify_one();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[test]
    fn fires_after_idle_delay_when_not_cancelled() {
        let count = Arc::new(AtomicUsize::new(0));
        let seen = count.clone();
        let reclaim = IdleReclaim::new(Duration::from_millis(30), move || {
            seen.fetch_add(1, Ordering::SeqCst);
        });
        reclaim.schedule();
        thread::sleep(Duration::from_millis(90));
        assert_eq!(count.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn cancel_prevents_reclaim() {
        let count = Arc::new(AtomicUsize::new(0));
        let seen = count.clone();
        let reclaim = IdleReclaim::new(Duration::from_millis(40), move || {
            seen.fetch_add(1, Ordering::SeqCst);
        });
        reclaim.schedule();
        thread::sleep(Duration::from_millis(10));
        reclaim.cancel();
        thread::sleep(Duration::from_millis(80));
        assert_eq!(count.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn rescheduling_coalesces_into_single_reclaim() {
        let count = Arc::new(AtomicUsize::new(0));
        let seen = count.clone();
        let reclaim = IdleReclaim::new(Duration::from_millis(40), move || {
            seen.fetch_add(1, Ordering::SeqCst);
        });
        reclaim.schedule();
        thread::sleep(Duration::from_millis(15));
        reclaim.schedule();
        thread::sleep(Duration::from_millis(15));
        assert_eq!(count.load(Ordering::SeqCst), 0);
        thread::sleep(Duration::from_millis(60));
        assert_eq!(count.load(Ordering::SeqCst), 1);
    }
}
