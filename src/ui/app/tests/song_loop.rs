//! The Song page's loop toggle (`l`): flipping the stored setting while the
//! song transport runs pushes the change to the transport so the current pass
//! finishes and then stops (or loops again), instead of looping forever.

use ratatui::crossterm::event::KeyCode;

use super::{app, generated, open_tracker, press};
use crate::ui::playback::PlaybackKind;
use crate::ui::screen::Tab;
use crate::ui::test_support::Call;

#[test]
fn toggling_loop_off_while_the_song_plays_updates_the_running_transport() {
    let (_directory, mut app, log) = app();
    generated(&mut app);
    app.tab = Tab::Song;
    assert!(app.song.as_ref().unwrap().playback.looping);
    press(&mut app, KeyCode::Char(' '));
    assert_eq!(app.playing, PlaybackKind::Song);
    assert!(app.is_playing());
    log.borrow_mut().clear();

    press(&mut app, KeyCode::Char('l'));
    assert!(!app.song.as_ref().unwrap().playback.looping);
    // The pass keeps playing; the transport stops when it ends.
    assert_eq!(app.playing, PlaybackKind::Song);
    assert!(app.is_playing());
    let calls = log.borrow().clone();
    assert!(
        calls
            .iter()
            .any(|call| matches!(call, Call::SetLooped(false))),
        "{calls:?}"
    );
    assert!(
        !calls
            .iter()
            .any(|call| matches!(call, Call::Play { .. } | Call::Stop)),
        "{calls:?}"
    );

    // Turning loop back on before the end resumes looping, still without a
    // restart or stop.
    press(&mut app, KeyCode::Char('l'));
    assert!(app.song.as_ref().unwrap().playback.looping);
    assert_eq!(app.playing, PlaybackKind::Song);
    assert!(app.is_playing());
    let calls = log.borrow().clone();
    assert!(
        calls
            .iter()
            .any(|call| matches!(call, Call::SetLooped(true))),
        "{calls:?}"
    );
    assert!(
        !calls
            .iter()
            .any(|call| matches!(call, Call::Play { .. } | Call::Stop)),
        "{calls:?}"
    );
}

#[test]
fn toggling_loop_while_stopped_only_changes_the_stored_setting() {
    let (_directory, mut app, log) = app();
    generated(&mut app);
    app.tab = Tab::Song;
    log.borrow_mut().clear();

    press(&mut app, KeyCode::Char('l'));
    assert!(!app.song.as_ref().unwrap().playback.looping);
    assert_eq!(app.playing, PlaybackKind::Stopped);
    let calls = log.borrow().clone();
    assert!(
        !calls
            .iter()
            .any(|call| matches!(call, Call::SetLooped(..) | Call::Play { .. } | Call::Stop)),
        "{calls:?}"
    );

    // The next transport start uses the stored setting.
    press(&mut app, KeyCode::Char(' '));
    let calls = log.borrow();
    let looped = calls.iter().find_map(|call| match call {
        Call::Play { looped, .. } => Some(*looped),
        _ => None,
    });
    assert_eq!(looped, Some(false));
}

#[test]
fn toggling_loop_while_the_tracker_plays_leaves_the_tracker_loop_alone() {
    let (_directory, mut app, log) = app();
    open_tracker(&mut app);
    press(&mut app, KeyCode::Enter);
    assert_eq!(app.playing, PlaybackKind::Tracker);
    assert!(app.is_playing());
    log.borrow_mut().clear();

    app.toggle_song_looping();
    assert!(!app.song.as_ref().unwrap().playback.looping);
    assert_eq!(app.playing, PlaybackKind::Tracker);
    assert!(app.is_playing());
    let calls = log.borrow().clone();
    assert!(
        !calls
            .iter()
            .any(|call| matches!(call, Call::SetLooped(..) | Call::Play { .. } | Call::Stop)),
        "{calls:?}"
    );
}
