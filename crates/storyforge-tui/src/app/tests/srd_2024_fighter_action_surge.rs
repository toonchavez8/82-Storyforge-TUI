use super::super::{App, Path};

#[test]
fn action_surge_shortcut_reports_when_no_duel_is_active() {
    use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

    let key = crate::action::UiAction::from(KeyEvent::new(KeyCode::Char('Q'), KeyModifiers::NONE));
    assert_eq!(key, crate::action::UiAction::UseActionSurge);

    let pack = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/srd-2024-fighter");
    let mut app = App::load_pack(&pack).expect("the Fighter campaign should load");
    app.update(key);
    assert!(app.creation_message.as_deref().is_some_and(|message| {
        message.contains("active Fighter turn") && message.contains("available use")
    }));
}
