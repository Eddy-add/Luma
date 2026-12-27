//! A small deadline queue. Every task has at most one wakeup, even in a burst
//! of window events. No worker thread, periodic scan or per-frame timer.
use std::time::Instant;

#[derive(Debug)]
pub struct Deadlines<T>(Vec<(T, Instant)>);
impl<T> Default for Deadlines<T> {
    fn default() -> Self {
        Self(Vec::with_capacity(16))
    }
}
impl<T: Copy + Eq> Deadlines<T> {
    pub fn schedule(&mut self, job: T, when: Instant, replace: bool) {
        if let Some((_, due)) = self.0.iter_mut().find(|(k, _)| *k == job) {
            if replace || when < *due {
                *due = when;
            }
        } else {
            self.0.push((job, when));
        }
    }
    pub fn pending(&self, job: T) -> bool {
        self.0.iter().any(|(k, _)| *k == job)
    }
    pub fn cancel(&mut self, job: T) {
        self.0.retain(|(k, _)| *k != job)
    }
    pub fn next_active(&self, active: impl Fn(T) -> bool) -> Option<Instant> {
        self.0.iter().filter(|(k, _)| active(*k)).map(|&(_, t)| t).min()
    }
    pub fn pop(&mut self, now: Instant, active: impl Fn(T) -> bool) -> Option<T> {
        let i = self.0.iter().enumerate().filter(|(_, (k, t))| *t <= now && active(*k)).min_by_key(|(_, (_, t))| *t)?.0;
        Some(self.0.swap_remove(i).0)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;
    #[test]
    fn no_busy_loop_in_a_game() {
        let mut d = Deadlines::default();
        let now = Instant::now();
        for _ in 0..10000 {
            d.schedule(0, now, false);
        }
        d.schedule(1, now + Duration::from_secs(8), false);
        assert_eq!(d.0.len(), 2);
        assert_eq!(d.next_active(|j| j != 0), Some(now + Duration::from_secs(8)));
        assert_eq!(d.pop(now, |j| j != 0), None);
        assert_eq!(d.pop(now, |_| true), Some(0));
        assert_eq!(d.pop(now, |_| true), None);
    }
    #[test]
    fn debounce_and_cancel() {
        let mut d = Deadlines::default();
        let now = Instant::now();
        for n in 1..=100 {
            d.schedule(1, now + Duration::from_millis(n), true)
        }
        d.schedule(1, now + Duration::from_millis(200), false);
        assert_eq!(d.next_active(|_| true), Some(now + Duration::from_millis(100)));
        d.cancel(1);
        assert_eq!(d.next_active(|_| true), None);
    }
}
