//! Game speed: the game menu's choice and the fast-forward key, turned into the
//! `anyconsole.speed` the corehost runs at (see `anyconsole_winhost::pace`).

/// The game menu's speeds, in screen order. A new game starts at 1.
pub const SPEEDS: [f32; 4] = [0.5, 1.0, 2.0, 4.0];

/// Holding the fast-forward key runs at least this fast (the same as on Android).
pub const FAST_FORWARD: f32 = 3.0;

/// The speed the game runs at: the menu's, or fast forward while the key is held.
/// Online it's always 1: the corehost keeps both devices at the same pace anyway.
pub fn effective(menu: f32, held: bool, online: bool) -> f32 {
    if online {
        1.0
    } else if held {
        menu.max(FAST_FORWARD)
    } else {
        menu
    }
}

/// Playing online right now: there is a session and it hasn't ended. One that ended by
/// itself (the other side left, the connection dropped) stays until "Stop", but the game
/// is alone again and the menu's speed applies.
pub fn online(session: bool, ended: bool) -> bool {
    session && !ended
}

/// The value of `option anyconsole.speed`: "0.5", "1", "2"...
pub fn option_value(speed: f32) -> String {
    speed.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_key_speeds_up_and_online_stays_normal() {
        assert_eq!(effective(1.0, false, false), 1.0);
        assert_eq!(effective(0.5, false, false), 0.5);
        assert_eq!(effective(1.0, true, false), FAST_FORWARD);
        assert_eq!(effective(0.5, true, false), FAST_FORWARD, "held in slow motion: fast forward");
        assert_eq!(effective(4.0, true, false), 4.0, "already faster than the key");
        assert_eq!(effective(4.0, false, true), 1.0);
        assert_eq!(effective(2.0, true, true), 1.0);
    }

    #[test]
    fn an_ended_session_is_not_online() {
        assert!(!online(false, false));
        assert!(online(true, false));
        assert!(!online(true, true), "the other side left: alone again");
        assert_eq!(effective(2.0, false, online(true, true)), 2.0);
    }

    #[test]
    fn option_values() {
        assert_eq!(SPEEDS.map(option_value), ["0.5", "1", "2", "4"]);
        assert_eq!(option_value(FAST_FORWARD), "3");
    }
}
