// SPDX-License-Identifier: AGPL-3.0-only
// Copyright 2026 James Conway and the Netweir contributors
//! Mutexes with a rank, so that no two can deadlock.
//!
//! A thread may only take a lock whose rank is higher than every lock it
//! already holds. Two threads can then never wait on each other, and one
//! thread can't wait on itself. Tests and `test-hooks` builds check this
//! on every lock and panic at the first lock taken out of order, whether
//! or not another thread was there to make it hang; other builds don't
//! check.
//!
//! The route state of an HTTP/3 client is one lock ([`ROUTES`]); what's
//! taken while it may be held is a leaf ([`LEAF`]), never held while
//! anything else is taken.

use std::ops::{Deref, DerefMut};
use std::sync::{Mutex, MutexGuard};

/// `Routes`' shared state.
pub(crate) const ROUTES: u8 = 10;
/// Session tickets and a connection's ECH retry configurations: taken
/// on their own, or last.
pub(crate) const LEAF: u8 = 20;

#[derive(Debug, Default)]
pub(crate) struct Ranked<T> {
    rank: u8,
    inner: Mutex<T>,
}

impl<T> Ranked<T> {
    pub(crate) const fn new(rank: u8, value: T) -> Self {
        Ranked {
            rank,
            inner: Mutex::new(value),
        }
    }

    /// The lock, after a thread that panicked holding it too: what it
    /// guards stays consistent between statements.
    pub(crate) fn lock(&self) -> Guard<'_, T> {
        check::taking(self.rank);
        Guard {
            inner: self.inner.lock().unwrap_or_else(|e| e.into_inner()),
            rank: self.rank,
        }
    }

    /// The lock, seen as one part of what it guards: dropping it lets the
    /// whole go.
    pub(crate) fn field<U>(
        &self,
        get: fn(&T) -> &U,
        get_mut: fn(&mut T) -> &mut U,
    ) -> Field<'_, T, U> {
        Field {
            guard: self.lock(),
            get,
            get_mut,
        }
    }
}

pub(crate) struct Guard<'a, T> {
    inner: MutexGuard<'a, T>,
    rank: u8,
}

impl<T> Deref for Guard<'_, T> {
    type Target = T;
    fn deref(&self) -> &T {
        &self.inner
    }
}

impl<T> DerefMut for Guard<'_, T> {
    fn deref_mut(&mut self) -> &mut T {
        &mut self.inner
    }
}

impl<T> Drop for Guard<'_, T> {
    fn drop(&mut self) {
        check::released(self.rank);
    }
}

pub(crate) struct Field<'a, T, U> {
    guard: Guard<'a, T>,
    get: fn(&T) -> &U,
    get_mut: fn(&mut T) -> &mut U,
}

impl<T, U> Deref for Field<'_, T, U> {
    type Target = U;
    fn deref(&self) -> &U {
        (self.get)(&self.guard)
    }
}

impl<T, U> DerefMut for Field<'_, T, U> {
    fn deref_mut(&mut self) -> &mut U {
        (self.get_mut)(&mut self.guard)
    }
}

#[cfg(any(test, feature = "test-hooks"))]
mod check {
    use std::cell::RefCell;

    thread_local! {
        static HELD: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
    }

    pub(super) fn taking(rank: u8) {
        HELD.with(|held| {
            let mut held = held.borrow_mut();
            if let Some(&top) = held.iter().max()
                && top >= rank
            {
                panic!("lock of rank {rank} taken while holding rank {top}: {held:?}");
            }
            held.push(rank);
        });
    }

    pub(super) fn released(rank: u8) {
        HELD.with(|held| {
            let mut held = held.borrow_mut();
            if let Some(at) = held.iter().rposition(|&r| r == rank) {
                held.remove(at);
            }
        });
    }
}

#[cfg(not(any(test, feature = "test-hooks")))]
mod check {
    pub(super) fn taking(_: u8) {}
    pub(super) fn released(_: u8) {}
}

#[cfg(test)]
mod tests {
    use super::{LEAF, ROUTES, Ranked};

    #[test]
    fn a_leaf_may_follow_routes_but_not_lead() {
        let (routes, leaf) = (Ranked::new(ROUTES, 0), Ranked::new(LEAF, 0));
        {
            let _r = routes.lock();
            let _l = leaf.lock();
        }
        let _l = leaf.lock();
        let taken = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| routes.lock().rank));
        assert!(taken.is_err(), "routes taken while a leaf was held");
    }

    #[test]
    fn the_same_lock_twice_panics_instead_of_hanging() {
        let routes = Ranked::new(ROUTES, (1, 2));
        let first = routes.field(|s| &s.0, |s| &mut s.0);
        let again = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            *routes.field(|s| &s.1, |s| &mut s.1)
        }));
        assert!(again.is_err());
        assert_eq!(*first, 1);
    }
}
