//! One reading of both clocks, for the time limits of the page's session.
//! `crumbkit_clock` reads the time (BASE-5); this module only pairs its two
//! readings.

use std::time::{Duration, Instant, SystemTime};

use crumbkit_clock::Clock;

/// One moment by the monotonic clock and by the wall clock.
///
/// On macOS the monotonic clock stops while the machine sleeps, and the
/// wall clock keeps counting. A time limit that both clocks measure ends
/// when either says that it has passed, so a sleeping machine cannot keep a
/// launch code or an idle session valid for longer than its limit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Moment {
    monotonic: Instant,
    wall: SystemTime,
}

impl Moment {
    /// Returns the moment at `monotonic` by the monotonic clock and `wall`
    /// by the wall clock.
    #[must_use]
    pub const fn new(monotonic: Instant, wall: SystemTime) -> Self {
        Self { monotonic, wall }
    }

    /// Returns the moment that `clock` reads now.
    #[must_use]
    pub fn read(clock: &dyn Clock) -> Self {
        Self::new(clock.now(), clock.wall())
    }

    /// Returns the moment by the wall clock.
    #[must_use]
    pub const fn wall(self) -> SystemTime {
        self.wall
    }

    /// Returns how long has passed from `earlier` to this moment: the
    /// longer of the two clocks' measures. A wall clock set back measures
    /// no time.
    #[must_use]
    pub fn since(self, earlier: Self) -> Duration {
        let monotonic = self.monotonic.saturating_duration_since(earlier.monotonic);
        let wall = self.wall.duration_since(earlier.wall).unwrap_or_default();
        monotonic.max(wall)
    }
}
