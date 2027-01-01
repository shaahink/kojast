//! What a script does to the input of the frames: its keys and clicks reach egui where the
//! system's own come in, and from the step `steady` on the pointer of the system does not.

use std::sync::Arc;

use egui::mutex::Mutex;

/// What a script does to the input of the frames.
#[derive(Default)]
pub struct Hands {
    /// What the script has pressed and the next frame has not read yet.
    pub pressed: Vec<egui::Event>,
    /// The script asked for `steady`: the pointer of the system is kept out of the window.
    /// It is wherever it happens to be, over another row in each run, and the row below
    /// it is drawn in another colour.
    pub is_alone: bool,
}

/// Gives what a script pressed to egui before it looks at the input of a frame, as if the
/// system had sent it.
#[derive(Default)]
pub struct Pressed {
    /// The hands of the script that plays.
    pub hands: Arc<Mutex<Hands>>,
    /// The window was told that the pointer of the system has left it.
    pub has_left: bool,
}

impl egui::Plugin for Pressed {
    fn debug_name(&self) -> &'static str {
        "the keys of a script"
    }

    fn input_hook(&mut self, _ctx: &egui::Context, input: &mut egui::RawInput) {
        use egui::Event::{MouseMoved, MouseWheel, PointerButton, PointerGone, PointerMoved};
        let mut hands = self.hands.lock();
        if hands.is_alone {
            let is_of_the_pointer = |event: &egui::Event| {
                matches!(
                    event,
                    PointerMoved(_)
                        | MouseMoved(_)
                        | PointerButton { .. }
                        | MouseWheel { .. }
                        | PointerGone
                )
            };
            input.events.retain(|event| !is_of_the_pointer(event));
            // Where it was before the script said so is forgotten, once.
            if !std::mem::replace(&mut self.has_left, true) {
                input.events.push(PointerGone);
            }
        }
        input.events.append(&mut hands.pressed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The pointer is over another row in each run, and that row is drawn in another
    /// colour: a steady script sees only the pointer it moves itself.
    #[test]
    fn a_steady_script_keeps_the_pointer_of_the_system_out() {
        let ctx = egui::Context::default();
        let hands = Arc::new(Mutex::new(Hands::default()));
        ctx.add_plugin(Pressed {
            hands: Arc::clone(&hands),
            has_left: false,
        });
        let frame = |of_the_system: egui::Pos2| {
            let input = egui::RawInput {
                events: vec![egui::Event::PointerMoved(of_the_system)],
                ..egui::RawInput::default()
            };
            let mut output = ctx.run_ui(input, |_| {});
            output.textures_delta.clear();
            ctx.input(|input| input.pointer.latest_pos())
        };
        let (here, there) = (egui::pos2(30.0, 40.0), egui::pos2(50.0, 60.0));
        assert_eq!(frame(here), Some(here));

        // Where it was is forgotten, and where it goes is not told.
        hands.lock().is_alone = true;
        assert_eq!(frame(there), None);
        assert_eq!(frame(here), None);

        // The script's own pointer is the only one.
        let of_the_script = egui::pos2(7.0, 8.0);
        let moved = egui::Event::PointerMoved(of_the_script);
        hands.lock().pressed.push(moved);
        assert_eq!(frame(there), Some(of_the_script));
        assert_eq!(frame(here), Some(of_the_script));
    }
}
