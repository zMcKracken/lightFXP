// SPDX-License-Identifier: GPL-3.0-or-later

//! FlashFXP "Transfer Graph": the speed of the transfers over the last
//! minutes, one reading a second. This is what is kept and how it is
//! scaled; the drawing is in `ui::graph`.

use std::collections::VecDeque;

use lightfxp_config::choices::GraphMonitor;

/// How many readings are kept: ten minutes of them.
pub const READINGS: usize = 600;

/// The readings of the speed, oldest first, in bytes per second.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SpeedGraph {
    readings: VecDeque<u64>,
}

/// What is going on when a reading is due.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Moment {
    /// The speed of the file being transferred, in bytes per second; zero
    /// when none is.
    pub speed: u64,
    /// Whether the queue is being worked through.
    pub transferring: bool,
    /// Whether a pane shows a site.
    pub connected: bool,
}

impl SpeedGraph {
    /// FlashFXP "Monitor": takes a reading if this is a moment the
    /// preferences say to watch. Returns whether one was taken.
    pub fn read(&mut self, monitor: GraphMonitor, moment: Moment) -> bool {
        let watched = match monitor {
            GraphMonitor::Continuously => true,
            GraphMonitor::DuringTransfer => moment.transferring,
            GraphMonitor::WhileConnected => moment.connected,
        };
        if watched {
            if self.readings.len() == READINGS {
                self.readings.pop_front();
            }
            self.readings.push_back(moment.speed);
        }
        watched
    }

    /// FlashFXP "Clear graph on connect", and whenever nothing of the past
    /// is to be shown.
    pub fn clear(&mut self) {
        self.readings.clear();
    }

    /// The readings, oldest first.
    pub fn readings(&self) -> impl DoubleEndedIterator<Item = u64> + ExactSizeIterator + '_ {
        self.readings.iter().copied()
    }

    /// The highest speed among the readings.
    #[must_use]
    pub fn highest(&self) -> u64 {
        self.readings.iter().copied().max().unwrap_or(0)
    }

    /// FlashFXP "Max Value": the speed the top of the graph stands for, in
    /// bytes per second. The one of the preferences, given there in
    /// kilobits per second; or, when that is zero, a round figure above
    /// the highest reading, and never less than 10 KB/s.
    #[must_use]
    pub fn ceiling(&self, maximum_kbps: u32) -> u64 {
        if maximum_kbps > 0 {
            return (u64::from(maximum_kbps) * 1000 / 8).max(1);
        }
        round_above(self.highest().max(8 * 1024))
    }
}

/// The first of 1, 2, 5, 10, 20, 50... times 1024 that is not below `speed`.
fn round_above(speed: u64) -> u64 {
    let mut step = 1024u64;
    loop {
        for factor in [1, 2, 5] {
            let round = step.saturating_mul(factor);
            if round >= speed {
                return round;
            }
        }
        match step.checked_mul(10) {
            Some(next) => step = next,
            None => return u64::MAX,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn moment(speed: u64, transferring: bool, connected: bool) -> Moment {
        Moment {
            speed,
            transferring,
            connected,
        }
    }

    #[test]
    fn readings_are_taken_when_the_preferences_say_to_watch() {
        let idle = moment(0, false, false);
        let connected = moment(0, false, true);
        let moving = moment(5000, true, true);

        let mut always = SpeedGraph::default();
        assert!(always.read(GraphMonitor::Continuously, idle));
        assert!(always.read(GraphMonitor::Continuously, moving));
        assert_eq!(always.readings().collect::<Vec<_>>(), [0, 5000]);

        let mut during = SpeedGraph::default();
        assert!(!during.read(GraphMonitor::DuringTransfer, idle));
        assert!(!during.read(GraphMonitor::DuringTransfer, connected));
        assert!(during.read(GraphMonitor::DuringTransfer, moving));
        assert_eq!(during.readings().collect::<Vec<_>>(), [5000]);

        let mut while_connected = SpeedGraph::default();
        assert!(!while_connected.read(GraphMonitor::WhileConnected, idle));
        assert!(while_connected.read(GraphMonitor::WhileConnected, connected));
        assert!(while_connected.read(GraphMonitor::WhileConnected, moving));
        assert_eq!(while_connected.readings().collect::<Vec<_>>(), [0, 5000]);

        while_connected.clear();
        assert_eq!(while_connected.readings().len(), 0);
        assert_eq!(while_connected.highest(), 0);
    }

    #[test]
    fn only_the_last_ten_minutes_are_kept() {
        let mut graph = SpeedGraph::default();
        for second in 0..(READINGS as u64 + 25) {
            graph.read(GraphMonitor::Continuously, moment(second, true, true));
        }
        assert_eq!(graph.readings().len(), READINGS);
        assert_eq!(graph.readings().next(), Some(25), "the oldest went first");
        assert_eq!(graph.highest(), READINGS as u64 + 24);
    }

    #[test]
    fn the_top_of_the_graph_is_the_value_chosen_or_a_round_one_above_the_readings() {
        let mut graph = SpeedGraph::default();
        // Nothing read yet: a small scale, not none.
        assert_eq!(graph.ceiling(0), 10 * 1024);
        graph.read(GraphMonitor::Continuously, moment(9 * 1024, true, true));
        assert_eq!(graph.ceiling(0), 10 * 1024);
        graph.read(GraphMonitor::Continuously, moment(1_500_000, true, true));
        assert_eq!(
            graph.ceiling(0),
            2000 * 1024,
            "the next of 1, 2, 5 times ten"
        );
        graph.read(GraphMonitor::Continuously, moment(2000 * 1024, true, true));
        assert_eq!(
            graph.ceiling(0),
            2000 * 1024,
            "a reading on the line stays on it"
        );
        // A value chosen is in kilobits per second: 1 mbps is 125 000 bytes.
        assert_eq!(graph.ceiling(1000), 125_000);
        assert_eq!(graph.ceiling(56), 7000);
        assert_eq!(graph.ceiling(1), 125);
        // Speeds no round figure can hold do not go round for ever.
        let mut absurd = SpeedGraph::default();
        absurd.read(GraphMonitor::Continuously, moment(u64::MAX, true, true));
        assert_eq!(absurd.ceiling(0), u64::MAX);
    }
}
