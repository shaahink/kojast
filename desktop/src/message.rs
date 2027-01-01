//! What can happen to the window, and what the window then does to the world outside it.
//!
//! A [`Message`] is something that happened: a key, a click, news of the engine, a step of
//! a script, a frame. `update` takes one and changes the model. An [`Effect`] is what is
//! left for the shell to do, since the update does no input and no output itself.

use std::path::PathBuf;

use kojast::View;

use crate::engine::{News, Wish};
use crate::listing::By;
use crate::pace::Attention;
use crate::platform::tray::Told;
use crate::settings::{Kept, Place};

/// What can be done with a row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    /// Open it with its program.
    Open,
    /// Show it in its folder.
    Reveal,
    /// Copy its whole path.
    CopyPath,
    /// Copy its name.
    CopyName,
    /// Copy the path of its folder.
    CopyFolder,
}

/// Where the picked row goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Move {
    /// So many rows down, or up if it is below zero.
    By(isize),
    /// To the first row that is loaded.
    First,
    /// To the last row that is loaded.
    Last,
}

/// Something that happened.
#[derive(Debug)]
pub enum Message {
    /// The engine's thread told something of the start with this number.
    News(u64, News),
    /// A frame began.
    FrameBegan,
    /// A frame was drawn and given to the display.
    FrameDrawn,
    /// How much of the window is seen.
    Attention(Attention),
    /// The search box holds another text.
    TextChanged(String),
    /// The field for the folder holds another text.
    RootChanged(String),
    /// An engine is wished for the folder in its field.
    Start,
    /// The view was chosen.
    ViewChosen(View),
    /// The other view was asked for.
    ViewToggled,
    /// The title of a column was clicked.
    ColumnChosen(By),
    /// The list is asked for again.
    Again,
    /// More rows are asked for.
    MoreWished,
    /// The picked row is moved.
    Move(Move),
    /// A row was clicked.
    Picked(usize),
    /// Something is to be done with the row at this place, or with the picked one.
    Act(Act, Option<usize>),
    /// The key for copying was pressed, without Shift.
    CopyPressed,
    /// Whether something is selected in the search box has changed.
    BoxSelects(bool),
    /// The table drew another list, or its rows down to another one than before, or it
    /// scrolled to where it was asked to: the last row it laid out.
    RowsInView(Option<usize>),
    /// The line between name and folder was dragged: the name's new share of their width.
    NameShare(f32),
    /// Escape was pressed.
    Escape,
    /// The panel about the index is opened or closed.
    PanelToggled,
    /// The page of help is opened or closed.
    HelpToggled,
    /// The page of help was closed.
    HelpClosed,
    /// Every path of the engine's problems is wished for.
    AllProblemsWished,
    /// Something was done outside, and this is to be said of it.
    Said(String),
    /// The window is at another place on the screen, or has another size.
    Placed(Place),
    /// The icon beside the clock.
    Tray(Told),
    /// The window was asked to close.
    CloseWished,
    /// The window is to be put away.
    PutAway,
    /// The text in the search box was selected, as `model.screen.presence` asks.
    TextSelected,
    /// A file or a folder was handed to the system.
    Opened,
    /// Whether closing puts the window away.
    StaysInTray(bool),
    /// Whether the window is put away when a file has opened.
    LeavesAfterOpening(bool),
    /// Whether Kojast is to be started at sign-in.
    AtSignIn(bool),
    /// Whether the system has it so.
    IsAtSignIn(bool),
    /// The engine is ended, if it is Kojast's own, and started again.
    EngineAgain,
    /// The settings were written, these, or could not be, and why.
    Written(Result<Box<Kept>, String>),
    /// The window ends after this.
    Ending,
    /// A script asks for a picture in this file.
    PictureWished(PathBuf),
    /// A script asks for what differs from run to run to be drawn as a fixed word.
    Steady,
    /// A script closes the window.
    Quit,
}

/// What the shell does for the update.
#[derive(Debug, PartialEq)]
pub enum Effect {
    /// Tell the engine's thread a wish.
    Ask(Wish),
    /// End an engine of the window's own now: the thread may be waiting for it.
    StopEngine,
    /// End it, and any that is still to be started: Kojast ends.
    EndEngine,
    /// Open this file or folder with its program.
    Open(PathBuf),
    /// Show it in its folder.
    Reveal(PathBuf),
    /// Put this text on the clipboard.
    Copy(String),
    /// Give the window this title.
    Title(String),
    /// Close the window.
    Close,
    /// Write what the window draws to this file.
    Picture(PathBuf),
    /// Do not close, though it was asked for.
    KeepOpen,
    /// Hide the window: the icon brings it back.
    Hide,
    /// Make the window small, where nothing else would bring it back.
    Minimize,
    /// Show the window and give it the keyboard.
    Show,
    /// Bring the window to where it was the last time.
    BackTo(Place),
    /// What the icon says.
    TraySays(String),
    /// Have Kojast started at sign-in, or no longer.
    AtSignIn(bool),
    /// Write to the file of the settings what differs between the two.
    Keep {
        /// The settings as they are now.
        kept: Box<Kept>,
        /// As the file was last given them, or held them at the start.
        before: Box<Kept>,
    },
    /// Draw another frame at once, though nothing has happened.
    Redraw,
    /// Write this line to the file of timings, if there is one.
    Log(String),
}
