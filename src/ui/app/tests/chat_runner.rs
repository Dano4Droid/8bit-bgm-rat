//! Chat runner seams at the app level (ticket 11): the installed
//! skill gate (warning + send refusal) and runner availability
//! display. The fake runner reports availability through its shared
//! handle; the real binary is covered in `ui::chat::omp` tests.

use ratatui::crossterm::event::KeyCode;

use super::chat::{enabled_app, frame_text, input_row, send};
use super::press;
use crate::ui::screen::Tab;

#[test]
fn missing_skill_warns_in_the_tab_and_refuses_sending() {
    let (directory, mut app, handle) = enabled_app();
    // Remove the installed skill the helper placed in the workspace.
    std::fs::remove_file(crate::ui::chat::skill::skill_path(directory.path()))
        .expect("skill removed");
    app.set_tab(Tab::Song);
    app.set_tab(Tab::Chat);
    press(&mut app, KeyCode::Tab);

    let text = frame_text(&mut app);
    assert!(text.contains("bgmrat-api skill missing"), "{text}");
    assert!(
        text.contains("assets/omp-skills/bgmrat-api/SKILL.md"),
        "copy instruction names the repo source: {text}"
    );
    assert!(
        text.contains(".omp/skills/bgmrat-api"),
        "target path shown: {text}"
    );

    send(&mut app, "please work");
    let text = frame_text(&mut app);
    assert!(
        text.contains("Send refused until the skill is installed."),
        "{text}"
    );
    assert!(handle.borrow().prompts.is_empty(), "nothing ran");
    assert!(input_row(&mut app).contains("please work"), "input kept");
}

#[test]
fn installed_skill_shows_no_warning_and_sends_normally() {
    let (_directory, mut app, handle) = enabled_app();
    let text = frame_text(&mut app);
    assert!(!text.contains("skill missing"), "{text}");
    send(&mut app, "all good");
    assert_eq!(handle.borrow().prompts, ["all good"]);
}

#[test]
fn runner_availability_is_shown_in_the_header() {
    let (_directory, mut app, handle) = enabled_app();
    handle.borrow_mut().availability = crate::ui::chat::RunnerAvailability::Available {
        version: "19.7.0".to_owned(),
        outdated: false,
    };
    let text = frame_text(&mut app);
    assert!(text.contains("omp 19.7.0"), "{text}");

    handle.borrow_mut().availability = crate::ui::chat::RunnerAvailability::Available {
        version: "19.0.0".to_owned(),
        outdated: true,
    };
    let text = frame_text(&mut app);
    assert!(text.contains("older than 19.4.1"), "{text}");

    handle.borrow_mut().availability = crate::ui::chat::RunnerAvailability::Unavailable {
        message: "omp not found: set BGMRAT_OMP_BIN".to_owned(),
    };
    let text = frame_text(&mut app);
    assert!(text.contains("BGMRAT_OMP_BIN"), "{text}");
}
