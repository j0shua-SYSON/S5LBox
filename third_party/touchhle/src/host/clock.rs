// Copyright (c) 2026 j0shua-SYSON. MIT licensed.
//! Time seen by one running app. Host I/O, logging and control deadlines
//! continue to use the host clock, including during a pause.
use std::time::{Duration, Instant, SystemTime};

#[derive(Default)]
pub(super) struct GuestClock {
    paused_at: Option<Instant>,
    elapsed_pause: Duration,
    frozen_at: Option<SystemTime>,
    elapsed_freeze: Duration,
}

impl GuestClock {
    pub(super) fn paused(&self) -> bool {
        self.paused_at.is_some()
    }

    /// Manual Pause freezes the entire app. Many games compute frame deltas
    /// from gettimeofday or CFAbsoluteTimeGetCurrent instead of Mach time.
    /// Losing focus alone suspends execution but keeps calendar time current.
    pub(super) fn set_activity(
        &mut self,
        manual: bool,
        inactive: bool,
        now: Instant,
        wall: SystemTime,
    ) {
        match (manual || inactive, self.paused_at) {
            (true, None) => self.paused_at = Some(now),
            (false, Some(start)) => {
                self.elapsed_pause += now.saturating_duration_since(start);
                self.paused_at = None;
            }
            _ => {}
        }
        match (manual, self.frozen_at) {
            (true, None) => self.frozen_at = Some(wall),
            (false, Some(start)) => {
                self.elapsed_freeze += wall.duration_since(start).unwrap_or_default();
                self.frozen_at = None;
            }
            _ => {}
        }
    }

    pub(super) fn monotonic(&self, now: Instant) -> Instant {
        self.paused_at.unwrap_or(now) - self.elapsed_pause
    }

    pub(super) fn wall(&self, now: SystemTime) -> SystemTime {
        self.frozen_at.unwrap_or(now) - self.elapsed_freeze
    }
}

#[test]
fn repeated_pause_and_focus_changes_do_not_charge_the_game() {
    let mut clock = GuestClock::default();
    let start = Instant::now();
    let wall = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000);
    let s = Duration::from_secs;
    clock.set_activity(true, false, start + s(3), wall + s(3));
    clock.set_activity(true, true, start + s(4), wall + s(4));
    clock.set_activity(true, false, start + s(8), wall + s(8));
    assert!(clock.paused());
    assert_eq!(clock.monotonic(start + s(12)), start + s(3));
    assert_eq!(clock.wall(wall + s(12)), wall + s(3));
    clock.set_activity(false, false, start + s(15), wall + s(15));
    clock.set_activity(false, false, start + s(16), wall + s(16));
    assert!(!clock.paused());
    assert_eq!(clock.monotonic(start + s(17)), start + s(5));
    assert_eq!(clock.wall(wall + s(17)), wall + s(5));

    // The wall clock can advance while the device's monotonic clock sleeps.
    clock.set_activity(true, false, start + s(17), wall + s(17));
    clock.set_activity(false, false, start + s(19), wall + s(40));
    assert_eq!(clock.monotonic(start + s(20)), start + s(6));
    assert_eq!(clock.wall(wall + s(41)), wall + s(6));
}

#[test]
fn background_only_keeps_dates_current_and_new_sessions_start_fresh() {
    let mut clock = GuestClock::default();
    let start = Instant::now();
    let wall = SystemTime::now();
    let s = Duration::from_secs;
    clock.set_activity(false, true, start, wall);
    assert!(clock.paused());
    assert_eq!(clock.wall(wall + s(2)), wall + s(2));
    clock.set_activity(true, true, start + s(2), wall + s(2));
    clock.set_activity(false, true, start + s(5), wall + s(5));
    assert!(clock.paused());
    clock.set_activity(false, false, start + s(7), wall + s(7));
    assert_eq!(clock.monotonic(start + s(8)), start + s(1));
    assert_eq!(clock.wall(wall + s(8)), wall + s(5));
    let fresh = GuestClock::default();
    assert_eq!(fresh.monotonic(start + s(8)), start + s(8));
    assert_eq!(fresh.wall(wall + s(8)), wall + s(8));
}
