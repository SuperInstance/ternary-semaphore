//! # ternary-semaphore
//!
//! A counting semaphore with a three-state capacity report and a priority
//! queue. It only counts: it does not block, and it does not touch a GPU.

use std::collections::VecDeque;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PermitState {
    Available = 1,
    AtCapacity = 0,
    Overcommitted = -1,
}

#[derive(Debug, Clone)]
pub struct Permit {
    pub id: u64,
    pub kernel: String,
    pub priority: i8,
}

/// What happened to a request: a permit now, or a place in the queue.
/// The id is the same one the [`Permit`] carries when it is admitted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Acquire {
    Granted(u64),
    Queued(u64),
}

pub struct TernarySemaphore {
    max_permits: usize,
    active: usize,
    wait_queue: VecDeque<Permit>,
    issued: u64,
    last_id: u64,
}

impl TernarySemaphore {
    pub fn new(max_permits: usize) -> Self {
        Self {
            max_permits,
            active: 0,
            wait_queue: VecDeque::new(),
            issued: 0,
            last_id: 0,
        }
    }

    pub fn state(&self) -> PermitState {
        if self.active < self.max_permits {
            PermitState::Available
        } else if self.active == self.max_permits {
            PermitState::AtCapacity
        } else {
            PermitState::Overcommitted
        }
    }

    /// Takes a permit if one is free. Otherwise the request is queued and
    /// this returns `None`; use [`Self::acquire_or_queue`] to learn its id.
    pub fn try_acquire(&mut self, kernel: &str, priority: i8) -> Option<u64> {
        match self.acquire_or_queue(kernel, priority) {
            Acquire::Granted(id) => Some(id),
            Acquire::Queued(_) => None,
        }
    }

    /// Takes a permit if one is free, otherwise joins the queue.
    pub fn acquire_or_queue(&mut self, kernel: &str, priority: i8) -> Acquire {
        let id = self.next_id();
        if self.active < self.max_permits {
            self.active += 1;
            self.issued += 1;
            Acquire::Granted(id)
        } else {
            self.wait_queue.push_back(Permit {
                id,
                kernel: kernel.into(),
                priority,
            });
            Acquire::Queued(id)
        }
    }

    pub fn force_acquire(&mut self, _kernel: &str) -> u64 {
        self.active += 1;
        self.issued += 1;
        self.next_id()
    }

    fn next_id(&mut self) -> u64 {
        self.last_id += 1;
        self.last_id
    }

    /// Frees one permit. If that leaves room, the waiter with the highest
    /// priority (the earliest among equals) is admitted and returned.
    pub fn release(&mut self) -> Option<Permit> {
        self.active = self.active.saturating_sub(1);
        if self.active < self.max_permits {
            self.admit_next()
        } else {
            None
        }
    }

    fn admit_next(&mut self) -> Option<Permit> {
        // `min_by_key` returns the first of equal keys, so reverse the priority.
        let idx = self
            .wait_queue
            .iter()
            .enumerate()
            .min_by_key(|(_, p)| std::cmp::Reverse(p.priority))
            .map(|(i, _)| i)?;
        let permit = self.wait_queue.remove(idx)?;
        self.active += 1;
        self.issued += 1;
        Some(permit)
    }

    /// Admits waiting permits, highest priority first, while there is room.
    pub fn drain_queue(&mut self) -> Vec<Permit> {
        let mut admitted = Vec::new();
        while self.active < self.max_permits {
            match self.admit_next() {
                Some(permit) => admitted.push(permit),
                None => break,
            }
        }
        admitted
    }

    pub fn active_count(&self) -> usize {
        self.active
    }
    pub fn waiting_count(&self) -> usize {
        self.wait_queue.len()
    }
    pub fn utilization(&self) -> f64 {
        self.active as f64 / self.max_permits.max(1) as f64
    }
    pub fn issued(&self) -> u64 {
        self.issued
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_available() {
        let sem = TernarySemaphore::new(4);
        assert_eq!(sem.state(), PermitState::Available);
    }

    #[test]
    fn test_at_capacity() {
        let mut sem = TernarySemaphore::new(2);
        sem.force_acquire("a");
        sem.force_acquire("b");
        assert_eq!(sem.state(), PermitState::AtCapacity);
    }

    #[test]
    fn test_acquire_release() {
        let mut sem = TernarySemaphore::new(2);
        let id = sem.try_acquire("kernel", 0);
        assert!(id.is_some());
        sem.release();
        assert_eq!(sem.active_count(), 0);
    }

    #[test]
    fn test_queue_when_full() {
        let mut sem = TernarySemaphore::new(1);
        sem.try_acquire("a", 0);
        let result = sem.try_acquire("b", 0);
        assert!(result.is_none());
        assert_eq!(sem.waiting_count(), 1);
    }

    #[test]
    fn test_drain_priority() {
        let mut sem = TernarySemaphore::new(1);
        sem.force_acquire("a"); // now full
        sem.try_acquire("low", -1); // queued
        sem.try_acquire("high", 1); // queued
                                    // Release auto-admits highest priority from queue
        let next = sem.release();
        assert!(next.is_some()); // auto-admitted from queue
        assert_eq!(sem.active_count(), 1);
    }

    #[test]
    fn test_utilization() {
        let mut sem = TernarySemaphore::new(4);
        sem.force_acquire("a");
        assert!((sem.utilization() - 0.25).abs() < 0.01);
    }

    #[test]
    fn test_overcommit() {
        let mut sem = TernarySemaphore::new(1);
        sem.force_acquire("a");
        sem.force_acquire("b"); // over
        assert_eq!(sem.state(), PermitState::Overcommitted);
    }
}
