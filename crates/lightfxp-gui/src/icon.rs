// SPDX-License-Identifier: GPL-3.0-or-later

//! FlashFXP "Use single color application icon": unless told to stay as
//! it is, the icon of the window says what the program is doing, with a
//! dot in a corner: red offline, orange connecting, blue connected, green
//! transferring.
//!
//! Where the system takes a window's icon from the program itself this
//! shows (Windows, X11); where it takes it from what is installed
//! (Wayland, the macOS dock) the icon stays the installed one.

/// What the program is doing, as far as its icon says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Activity {
    /// No pane shows a site.
    Offline,
    /// A pane is being connected.
    Connecting,
    /// A pane shows a site.
    Connected,
    /// The queue is being worked through.
    Transferring,
}

impl Activity {
    /// The one that counts: a transfer before a connection being made,
    /// that before a connection held, that before nothing.
    #[must_use]
    pub const fn of(transferring: bool, connecting: bool, connected: bool) -> Self {
        if transferring {
            Self::Transferring
        } else if connecting {
            Self::Connecting
        } else if connected {
            Self::Connected
        } else {
            Self::Offline
        }
    }

    /// The colour of the dot, as red, green and blue.
    #[must_use]
    pub const fn colour(self) -> [u8; 3] {
        match self {
            Self::Offline => [0xe5, 0x39, 0x35],
            Self::Connecting => [0xfb, 0x8c, 0x00],
            Self::Connected => [0x1e, 0x88, 0xe5],
            Self::Transferring => [0x43, 0xa0, 0x47],
        }
    }
}

/// What the icon of the window shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shown {
    /// The icon as it is: "Use single color application icon".
    Plain,
    /// The icon with the dot of an activity.
    Saying(Activity),
}

/// An icon with a dot of that colour in its lower right corner, ringed in
/// white so that it stands out on anything. `pixels` are `width` by
/// `height`, four bytes each: red, green, blue, opacity. An icon whose
/// size does not match its pixels comes back as it is.
#[must_use]
pub fn with_dot(pixels: &[u8], width: u32, height: u32, colour: [u8; 3]) -> Vec<u8> {
    let mut marked = pixels.to_vec();
    let (wide, high) = (width as usize, height as usize);
    if wide == 0 || high == 0 || pixels.len() != wide * high * 4 {
        return marked;
    }
    // A dot over a third of the icon across, its centre a sixth in from
    // the corner: whole numbers throughout, scaled by twelve.
    let side = wide.min(high);
    let (radius, ring) = (side * 2, side / 2 + 6);
    let (centre_x, centre_y) = (wide * 12 - radius - 6, high * 12 - radius - 6);
    for row in 0..high {
        for column in 0..wide {
            let (x, y) = (column * 12 + 6, row * 12 + 6);
            let apart = x.abs_diff(centre_x).pow(2) + y.abs_diff(centre_y).pow(2);
            let paint = if apart <= (radius - ring.min(radius)).pow(2) {
                Some(colour)
            } else if apart <= radius.pow(2) {
                Some([0xff, 0xff, 0xff])
            } else {
                None
            };
            if let (Some([red, green, blue]), Some(pixel)) = (
                paint,
                marked.get_mut((row * wide + column) * 4..(row * wide + column) * 4 + 4),
            ) {
                pixel.copy_from_slice(&[red, green, blue, 0xff]);
            }
        }
    }
    marked
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_activity_that_counts_is_the_busiest() {
        assert_eq!(Activity::of(false, false, false), Activity::Offline);
        assert_eq!(Activity::of(false, false, true), Activity::Connected);
        assert_eq!(Activity::of(false, true, true), Activity::Connecting);
        assert_eq!(Activity::of(true, true, true), Activity::Transferring);
        assert_eq!(Activity::of(true, false, false), Activity::Transferring);
        // Four states, four colours.
        let colours = [
            Activity::Offline,
            Activity::Connecting,
            Activity::Connected,
            Activity::Transferring,
        ]
        .map(Activity::colour);
        for (index, colour) in colours.iter().enumerate() {
            assert!(!colours[..index].contains(colour), "{colour:?}");
        }
    }

    #[test]
    fn the_dot_is_in_the_lower_right_corner_and_nowhere_else() {
        let (width, height) = (32u32, 32u32);
        let plain = vec![0x10u8; (width * height * 4) as usize];
        let colour = Activity::Connected.colour();
        let marked = with_dot(&plain, width, height, colour);
        assert_eq!(marked.len(), plain.len());
        let pixel = |image: &[u8], x: u32, y: u32| {
            let at = ((y * width + x) * 4) as usize;
            [image[at], image[at + 1], image[at + 2], image[at + 3]]
        };
        // The middle of the dot has its colour, fully opaque.
        assert_eq!(
            pixel(&marked, 26, 26),
            [colour[0], colour[1], colour[2], 0xff]
        );
        // Around it, a white ring.
        let ring = (0..width)
            .filter(|x| pixel(&marked, *x, 26) == [0xff, 0xff, 0xff, 0xff])
            .count();
        assert!(ring >= 2, "{ring} white pixels across the dot");
        // The other three quarters of the icon are untouched.
        for (x, y) in [(0, 0), (31, 0), (0, 31), (10, 10), (16, 4), (4, 16)] {
            assert_eq!(pixel(&marked, x, y), [0x10; 4], "({x}, {y})");
        }
        // Another state, another colour in the same place.
        let green = with_dot(&plain, width, height, Activity::Transferring.colour());
        assert_ne!(pixel(&green, 26, 26), pixel(&marked, 26, 26));
    }

    #[test]
    fn an_icon_that_is_not_what_it_says_is_left_alone() {
        let odd = vec![1u8; 10];
        assert_eq!(with_dot(&odd, 4, 4, [0, 0, 0]), odd);
        assert_eq!(with_dot(&[], 0, 0, [0, 0, 0]), Vec::<u8>::new());
        // Not square: the dot follows the shorter side and stays inside.
        let wide = vec![0u8; 64 * 16 * 4];
        let marked = with_dot(&wide, 64, 16, [9, 9, 9]);
        assert_eq!(marked.len(), wide.len());
        assert!(marked != wide);
    }
}
