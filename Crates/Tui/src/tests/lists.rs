//! The skill list in add, init and remove through the interface: shown with the question, written into the
//! same backup run as the skills, and left alone where a project has none.

use skillmirror_core::backup::{Backups, Subject};
use skillmirror_core::config::Dirs;

use super::place_support::{add_to, place, selected_page};
use super::{Harness, world};
use crate::input::Code;

const LIST: &str = "skills = [\"astro\"]\n";

fn manifest_entries(ui: &Harness) -> usize {
    let dirs = Dirs::under(&ui.world.path().join("home"));
    let run = Backups::in_dirs(&dirs).latest().unwrap();
    run.entries
        .iter()
        .filter(|e| e.entry.subject == Subject::Manifest)
        .count()
}

#[test]
fn add_shows_the_name_it_puts_in_the_list_and_writes_it_with_the_skill() {
    let world = world();
    world.project_file("two/skillmirror.toml", LIST);
    let mut ui = Harness::new(world);
    add_to(&mut ui, "two");
    selected_page(&mut ui);
    // astro, coding, tmux: tick tmux.
    ui.press('j').press('j').press(' ');
    ui.code(Code::Enter).wait_confirm();
    let page = ui.screen();
    assert!(
        page.contains("Skill list skillmirror.toml: + skill tmux"),
        "{page}"
    );
    assert_eq!(
        ui.world.read("projects/two/skillmirror.toml"),
        LIST,
        "nothing is written before yes"
    );

    ui.press('y').wait_done();

    let list = ui.world.read("projects/two/skillmirror.toml");
    assert!(list.contains("\"tmux\""), "{list}");
    assert!(list.contains("\"astro\""), "the old name stays: {list}");
    assert_eq!(
        manifest_entries(&ui),
        1,
        "the list is in the run of the skill"
    );
    assert!(ui.screen().contains("Skill list"), "{}", ui.screen());
}

#[test]
fn add_into_a_project_without_a_list_makes_none() {
    let mut ui = Harness::new(world());
    add_to(&mut ui, "two");
    ui.press('j').press('j').press(' ');
    ui.code(Code::Enter).wait_confirm();
    assert!(!ui.screen().contains("Skill list"), "{}", ui.screen());
    ui.press('y').wait_done();

    assert!(!ui.world.exists("projects/two/skillmirror.toml"));
    assert_eq!(manifest_entries(&ui), 0);
}

#[test]
fn a_skill_the_list_keeps_as_local_is_refused_before_anything_is_written() {
    let world = world();
    world.project_file("two/skillmirror.toml", "local = [\"tmux\"]\n");
    let mut ui = Harness::new(world);
    add_to(&mut ui, "two");
    ui.press('j').press('j').press(' ');
    ui.code(Code::Enter);
    ui.wait_for("the refusal", |app| {
        matches!(&app.screen, crate::app::Screen::Work(w) if matches!(w.phase, crate::screens::Phase::Failed(_)))
    });

    assert!(!ui.world.exists("projects/two/.agents/skills/tmux"));
    assert!(ui.screen().contains("tmux"), "{}", ui.screen());
}

#[test]
fn init_writes_the_first_list_and_does_not_list_the_mandatory_skills() {
    let mut ui = Harness::new(world());
    ui.open("Init");
    ui.code(Code::Enter);
    assert_eq!(place(&ui).stage, crate::screens::Stage::Name);
    ui.type_text("fresh").code(Code::Enter).wait_select();
    ui.press('m').press('d');
    // astro is the first row and not mandatory: tick it with the two mandatory skills.
    ui.press(' ').code(Code::Enter).wait_confirm();
    let page = ui.screen();
    assert!(
        page.contains("Skill list skillmirror.toml: + skill astro"),
        "{page}"
    );

    ui.press('y').wait_done();

    let list = ui.world.read("projects/fresh/skillmirror.toml");
    assert!(list.contains("\"astro\""), "{list}");
    assert!(!list.contains("coding") && !list.contains("tmux"), "{list}");
    assert_eq!(manifest_entries(&ui), 1);
}

#[test]
fn remove_takes_the_name_out_of_the_list_and_keeps_the_names_it_did_not_remove() {
    let world = world();
    world.project_file("one/skillmirror.toml", "skills = [\"astro\", \"other\"]\n");
    let mut ui = Harness::new(world);
    ui.open("Remove").wait_select();
    ui.press(' ').code(Code::Enter);
    assert!(ui.screen().contains("has a skill list"));
    ui.press('y').wait_done();

    assert!(!ui.world.exists("projects/one/.agents/skills/astro"));
    let list = ui.world.read("projects/one/skillmirror.toml");
    assert!(!list.contains("astro"), "{list}");
    assert!(list.contains("\"other\""), "{list}");
    assert_eq!(manifest_entries(&ui), 1);
}

#[test]
fn remove_leaves_a_project_without_a_list_without_one() {
    let mut ui = Harness::new(world());
    ui.open("Remove").wait_select();
    ui.press(' ').code(Code::Enter).press('y').wait_done();

    assert!(!ui.world.exists("projects/one/skillmirror.toml"));
    assert_eq!(manifest_entries(&ui), 0);
}
