// SPDX-License-Identifier: GPL-3.0-or-later

//! FlashFXP "Minimize to system tray": a window that is minimised leaves
//! the taskbar for an icon in the tray, and a click on the icon brings it
//! back. This is what decides when; putting an icon in a tray is the job
//! of a [`Driver`], which only the real program has.
//!
//! Not every system lets a program do this: under Wayland a program is
//! not told that its window was minimised, and cannot put a window away
//! at all. There the icon stays in the tray for as long as the preference
//! is on, says what is going on, and a click on it brings the window to
//! the front; the window itself stays where the desktop keeps it.

/// How the icon is to look.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Look {
    /// What it says under the pointer.
    pub tooltip: String,
    /// The entry of its menu that brings the window back, in front.
    pub show: String,
    /// The entry of its menu that ends the program.
    pub quit: String,
}

/// What the user asked of the icon.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Asked {
    /// A click on the icon, or the first entry of its menu: the window
    /// back, in front.
    Show,
    /// The program is to end.
    Quit,
}

/// Something that can put an icon in the tray of the system.
pub trait Driver {
    /// Whether the system has a tray for the icon to be seen in. A
    /// window is put away only while this is so: an icon nobody can see
    /// brings nothing back.
    fn available(&mut self) -> bool;
    /// Whether windows can be put away on this system, and a program is
    /// told when its window was minimised. Under Wayland neither is so,
    /// and what the windowing reports there ("not minimised", always) is
    /// not to be believed.
    fn puts_windows_away(&self) -> bool;
    /// Shows the icon looking like this, or takes it away.
    fn show(&mut self, look: Option<&Look>);
    /// What the user asked of the icon since the last time, one at a time.
    fn asked(&mut self) -> Option<Asked>;
}

/// What is to be done with the window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Move {
    /// Nothing.
    Stay,
    /// Put it away: it no longer shows anywhere but as the icon.
    Hide,
    /// Bring it back, in front.
    Restore,
}

/// Where the window is, as far as the tray is concerned.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Minimizer {
    /// Whether the window was put away.
    hidden: bool,
    /// Whether the window has been seen not minimised since it was last
    /// brought back: a system takes a moment to say so, and until it does
    /// "minimised" is old news, not a reason to put the window away again.
    armed: bool,
}

impl Minimizer {
    /// Whether the window was put away.
    #[must_use]
    pub const fn hidden(self) -> bool {
        self.hidden
    }

    /// Whether the icon belongs in the tray: while the window is put
    /// away, and all the time where windows cannot be put away (there
    /// `minimized` is `None`).
    #[must_use]
    pub const fn icon_shown(self, wanted: bool, minimized: Option<bool>) -> bool {
        wanted && (self.hidden || minimized.is_none())
    }

    /// One look at how things stand: `wanted` is the preference (with an
    /// icon to be had), `minimized` what the system says of the window,
    /// `None` where windows cannot be put away, `asked` what the user
    /// asked of the icon.
    pub fn step(&mut self, wanted: bool, minimized: Option<bool>, asked: Option<Asked>) -> Move {
        if minimized == Some(false) {
            self.armed = true;
        }
        let wish = match asked {
            // Without the icon a window put away could not be had back.
            _ if !wanted => self.hidden.then_some(Move::Restore),
            Some(Asked::Quit) => self.hidden.then_some(Move::Restore),
            // Back if it was away; in front in any case.
            Some(Asked::Show) => Some(Move::Restore),
            None if minimized == Some(true) && self.armed && !self.hidden => Some(Move::Hide),
            None => None,
        };
        match wish {
            Some(Move::Hide) => self.hidden = true,
            Some(Move::Restore) => {
                self.hidden = false;
                self.armed = false;
            }
            _ => {}
        }
        wish.unwrap_or(Move::Stay)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_that_is_minimised_goes_to_the_tray_and_a_click_brings_it_back() {
        let mut window = Minimizer::default();
        // On screen, and the system says so.
        assert_eq!(window.step(true, Some(false), None), Move::Stay);
        assert!(!window.icon_shown(true, Some(false)), "no icon meanwhile");
        // Minimised: away, once.
        assert_eq!(window.step(true, Some(true), None), Move::Hide);
        assert!(window.hidden() && window.icon_shown(true, Some(true)));
        assert_eq!(window.step(true, Some(true), None), Move::Stay);
        // A click on the icon.
        assert_eq!(
            window.step(true, Some(true), Some(Asked::Show)),
            Move::Restore
        );
        assert!(!window.hidden());
        // The system still says "minimised" for a moment: not put away again.
        assert_eq!(window.step(true, Some(true), None), Move::Stay);
        assert_eq!(window.step(true, Some(false), None), Move::Stay);
        // Minimised anew: away again.
        assert_eq!(window.step(true, Some(true), None), Move::Hide);
    }

    #[test]
    fn a_window_minimised_from_the_start_is_left_alone_until_seen_otherwise() {
        let mut window = Minimizer::default();
        assert_eq!(window.step(true, Some(true), None), Move::Stay);
        assert_eq!(window.step(true, Some(false), None), Move::Stay);
        assert_eq!(window.step(true, Some(true), None), Move::Hide);
    }

    #[test]
    fn where_windows_cannot_be_put_away_the_icon_stays_and_brings_the_window_forward() {
        let mut window = Minimizer::default();
        assert_eq!(window.step(true, None, None), Move::Stay);
        assert!(window.icon_shown(true, None), "there all the time");
        // A click: in front, never away.
        assert_eq!(window.step(true, None, Some(Asked::Show)), Move::Restore);
        assert!(!window.hidden());
        assert_eq!(window.step(true, None, None), Move::Stay);
        assert_eq!(window.step(true, None, Some(Asked::Show)), Move::Restore);
        assert!(!window.hidden() && window.icon_shown(true, None));
    }

    #[test]
    fn the_window_is_never_left_put_away_without_an_icon_to_bring_it_back() {
        // The preference turned off while the window is away.
        let mut window = Minimizer::default();
        window.step(true, Some(false), None);
        assert_eq!(window.step(true, Some(true), None), Move::Hide);
        assert_eq!(window.step(false, Some(true), None), Move::Restore);
        assert!(!window.hidden() && !window.icon_shown(false, Some(true)));
        // Off: minimising is only minimising, and the icon asks in vain.
        assert_eq!(window.step(false, Some(false), None), Move::Stay);
        assert_eq!(window.step(false, Some(true), None), Move::Stay);
        assert_eq!(window.step(false, None, Some(Asked::Show)), Move::Stay);
        assert_eq!(
            window.step(false, Some(false), Some(Asked::Show)),
            Move::Stay
        );
        assert!(!window.icon_shown(false, None));

        // Ending the program from the icon brings the window back first:
        // it may have something to ask.
        let mut away = Minimizer::default();
        away.step(true, Some(false), None);
        assert_eq!(away.step(true, Some(true), None), Move::Hide);
        assert_eq!(
            away.step(true, Some(true), Some(Asked::Quit)),
            Move::Restore
        );
        // Already on screen: nothing to bring back.
        assert_eq!(away.step(true, Some(true), Some(Asked::Quit)), Move::Stay);
    }
}
