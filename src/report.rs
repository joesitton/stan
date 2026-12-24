//! What commands print: colored badges in a terminal, plain text everywhere else, and JSON.

use std::io::{self, Write};

use anstream::{AutoStream, ColorChoice};
use anstyle::{AnsiColor, Style};
use serde::Serialize;

/// What a badge says about its result.
#[derive(Clone, Copy)]
pub enum Tone {
    Good,
    Bad,
    Info,
}

impl Tone {
    /// Bright, because black text is hard to read on the normal colors.
    fn color(self) -> AnsiColor {
        match self {
            Self::Good => AnsiColor::BrightGreen,
            Self::Bad => AnsiColor::BrightRed,
            Self::Info => AnsiColor::BrightBlue,
        }
    }
}

/// A label for standard output. Without color it is just its text.
pub fn badge(text: &str, tone: Tone) -> String {
    if AutoStream::choice(&io::stdout()) == ColorChoice::Never {
        return text.to_owned();
    }
    let style = Style::new()
        .bold()
        .fg_color(Some(AnsiColor::Black.into()))
        .bg_color(Some(tone.color().into()));
    format!("{style} {text} {style:#}")
}

/// Text that matters less than the rest.
pub fn muted(text: &str) -> String {
    let style = Style::new().dimmed();
    format!("{style}{text}{style:#}")
}

/// Text moved two columns to the right, with a line break at the end. Empty lines stay empty.
pub fn indented(text: &str) -> String {
    let indent = |line: &str| match line {
        "" => "\n".to_owned(),
        line => format!("  {line}\n"),
    };
    text.lines().map(indent).collect()
}

pub fn print_json(value: &impl Serialize) -> io::Result<()> {
    print(|out| {
        serde_json::to_writer_pretty(&mut *out, value)?;
        writeln!(out)
    })
}

/// Write to standard output. A reader that stops early, such as `head`, is not an error, so the command still exits
/// with the code its result deserves.
pub fn print(write: impl FnOnce(&mut dyn Write) -> io::Result<()>) -> io::Result<()> {
    let mut out = anstream::stdout().lock();
    match write(&mut out).and_then(|()| out.flush()) {
        Err(error) if error.kind() == io::ErrorKind::BrokenPipe => Ok(()),
        result => result,
    }
}
