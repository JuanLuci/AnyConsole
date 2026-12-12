//! Whether the game runs behind the game menu.

/// The game is paused while the menu is open, unless it's online right now: the other
/// side would wait for it. A session that ended by itself (see [`crate::speed::online`])
/// leaves the game alone again, so it pauses like an offline one.
pub fn wanted(menu_open: bool, online: bool) -> bool {
    menu_open && !online
}

/// What to tell the corehost: `Some(true)` pause, `Some(false)` resume, `None` nothing.
/// The pause and resume commands wait for an answer, so they only go out on a change.
pub fn change(paused_now: bool, menu_open: bool, online: bool) -> Option<bool> {
    let want = wanted(menu_open, online);
    (want != paused_now).then_some(want)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_menu_pauses_only_offline() {
        assert_eq!(change(false, true, false), Some(true), "offline: the menu pauses");
        assert_eq!(change(true, false, false), Some(false), "closing it resumes");
        assert_eq!(change(false, true, true), None, "online: it keeps running");
        assert_eq!(change(false, false, true), None, "and closing changes nothing");
    }

    #[test]
    fn a_session_that_ended_before_the_menu_opened() {
        let online = crate::speed::online(true, true);
        assert_eq!(change(false, true, online), Some(true));
        assert_eq!(change(true, false, online), Some(false));
    }

    #[test]
    fn a_session_that_ends_while_the_menu_is_open() {
        let mut paused = false;
        for (ended, want) in [(false, None), (false, None), (true, Some(true)), (true, None)] {
            let got = change(paused, true, crate::speed::online(true, ended));
            assert_eq!(got, want, "ended: {ended}");
            paused = got.unwrap_or(paused);
        }
        assert!(paused, "alone again behind the menu: paused");
        assert_eq!(change(paused, false, false), Some(false), "closing the menu resumes");
    }
}
