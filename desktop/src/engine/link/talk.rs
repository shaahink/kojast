//! Lines to an engine and from it, over its input and its output.

use std::io::{BufRead, BufReader, Read, Write};

/// Lines to an engine and from it.
pub struct Talk {
    /// `None` once it is closed, which tells the engine to end.
    pub(super) input: Option<Box<dyn Write + Send>>,
    output: Box<dyn BufRead + Send>,
}

impl Talk {
    /// Over these two. The engine at the other end has not been read from yet.
    pub fn over(input: impl Write + Send + 'static, output: impl Read + Send + 'static) -> Self {
        Talk {
            input: Some(Box::new(input)),
            // An answer of some hundred rows is read in one piece.
            output: Box::new(BufReader::with_capacity(256 << 10, output)),
        }
    }

    pub(super) fn send(&mut self, line: &str) -> std::io::Result<()> {
        let input = self.input.as_mut().ok_or(std::io::ErrorKind::BrokenPipe)?;
        input.write_all(line.as_bytes())?;
        input.write_all(b"\n")?;
        input.flush()
    }

    /// The next line, with its end. Without that the engine ended before it had said all.
    pub(super) fn line(&mut self) -> Result<Vec<u8>, String> {
        let mut line = Vec::new();
        match self.output.read_until(b'\n', &mut line) {
            Ok(_) if line.ends_with(b"\n") => Ok(line),
            Ok(0) => Err("its output ended".into()),
            Ok(_) => Err("its output ended in the middle of a line".into()),
            Err(e) => Err(format!("its output could not be read: {e}")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An engine that ended in the middle of an answer has given none: a line counts only
    /// with its end, however much of it came.
    #[test]
    fn a_line_without_its_end_is_no_answer() {
        let output = &b"{\"total\":1}\n{\"total\":2"[..];
        let mut talk = Talk::over(std::io::sink(), output);
        assert_eq!(talk.line(), Ok(b"{\"total\":1}\n".to_vec()));
        let cut = "its output ended in the middle of a line";
        assert_eq!(talk.line(), Err(cut.to_string()));
        assert_eq!(talk.line(), Err("its output ended".to_string()));
    }
}
