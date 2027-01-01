//! The tests of `script/player.rs`.

use super::*;

#[test]
fn a_script_is_played_as_many_rounds_as_it_says() -> Result<(), String> {
    let steps = script::parse("show\nhide\nrounds 3\nquit\n")?;
    let mut player = Player::new(&egui::Context::default(), steps);
    let (mut asked, mut frames) = (Vec::new(), 0);
    loop {
        let (message, next) = player.step(true, false, &mut Vec::new());
        asked.extend(message);
        frames += 1;
        if matches!(next, Next::Over) || frames > 20 {
            break;
        }
    }
    let hidden = asked.iter().filter(|one| matches!(one, Message::PutAway));
    assert_eq!(hidden.count(), 3);
    assert!(matches!(asked.last(), Some(Message::Quit)));
    Ok(())
}
