//! The conversation on the engine's own standard input and output: a line, its answer, the
//! next line. There are no deadlines and no bounds here; whoever started the engine can
//! hold up only this.

use std::io::{self, BufRead, Write};
use std::path::Path;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};

use crate::Error;
use crate::protocol::Refusal;
use crate::questions::Questions;
use crate::threads::start;

/// One write and one flush.
pub fn write_line(out: &mut impl Write, line: &[u8]) -> Result<(), Error> {
    let written = out.write_all(line).and_then(|()| out.flush());
    written.map_err(|e| Error::io("write to", Path::new("the output"), e))
}

/// The way of the answers to the thread that writes them. One piece of an answer at a time is
/// there or being written, so of a large one no more than two are held, with the one in the
/// making.
struct Output {
    pieces: Sender<Vec<u8>>,
    /// Told after each.
    written: Receiver<()>,
    is_writing: bool,
}

impl Output {
    /// Waits until all is written. An error means that nobody is left to be told anything: the
    /// other thread has said why.
    fn settle(&mut self) -> io::Result<()> {
        if std::mem::take(&mut self.is_writing) {
            let written = self.written.recv();
            written.map_err(|_| io::ErrorKind::BrokenPipe)?;
        }
        Ok(())
    }

    fn send(&mut self, piece: &[u8]) -> io::Result<()> {
        self.settle()?;
        let sent = self.pieces.send(piece.to_vec());
        sent.map_err(|_| io::ErrorKind::BrokenPipe)?;
        self.is_writing = true;
        Ok(())
    }
}

/// Attends to our own input and output: one thread reads and answers, one writes. A line is
/// answered when the answer before it has been written, so a parent process that does not
/// read holds up only itself. It is read before that, so the first line can be answered
/// while the first line of output, after which `out` comes, is still held up. `ended` is
/// told once how it came to an end.
pub fn converse<W: Write + Send + 'static>(
    mut commands: impl BufRead + Send + 'static,
    out: Receiver<W>,
    questions: &Arc<Questions>,
    root: &Path,
    ended: impl Fn(Result<(), Error>) + Clone + Send + 'static,
) -> Result<(), Error> {
    let (pieces, to_write) = channel::<Vec<u8>>();
    let (tell, written) = channel();
    let mut output = Output {
        pieces,
        written,
        is_writing: false,
    };
    let (reading, broken, root) = (Arc::clone(questions), ended.clone(), root.to_path_buf());
    start(move || {
        // An error means that nobody is left to be told anything.
        let Ok(mut out) = out.recv() else { return };
        for piece in to_write {
            if let Err(e) = write_line(&mut out, &piece) {
                broken(Err(e));
                return;
            }
            if tell.send(()).is_err() {
                return;
            }
        }
    })?;
    start(move || {
        let how = loop {
            let mut line = Vec::new();
            let read = commands.read_until(b'\n', &mut line);
            // After the last line too: its answer is written before we say it is over. If
            // that failed, the other thread has said so.
            if output.settle().is_err() {
                return;
            }
            match read {
                Err(e) => break Err(Error::io("read the commands for", &root, e)),
                Ok(0) => break Ok(()),
                Ok(_) => {}
            }
            if line.ends_with(b"\n") {
                line.pop();
            }
            let mut to = |piece: &[u8]| output.send(piece);
            let sent = match String::from_utf8(line) {
                Ok(line) => reading.answer_to(&line, usize::MAX, &mut to),
                Err(_) => Some(to(&Refusal::NotText.line())),
            };
            // Nothing if the engine ends.
            if !sent.is_some_and(|sent| sent.is_ok()) {
                return;
            }
        };
        ended(how);
    })
}
