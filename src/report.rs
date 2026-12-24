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
    Warning,
    Info,
}

impl Tone {
    /// Bright, because black text is hard to read on the normal colors.
    fn color(self) -> AnsiColor {
        match self {
            Self::Good => AnsiColor::BrightGreen,
            Self::Bad => AnsiColor::BrightRed,
            Self::Warning => AnsiColor::BrightYellow,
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

/// Text that stands out from the rest.
pub fn strong(text: &str) -> String {
    let style = Style::new().bold();
    format!("{style}{text}{style:#}")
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

/// Names in two indented columns, read from top to bottom. The width is that of the widest name in either column.
pub fn columns(names: &[&str], width: usize) -> String {
    let (left, right) = names.split_at(names.len().div_ceil(2));
    let row = |(index, name): (usize, &&str)| match right.get(index) {
        Some(second) => format!("  {name:width$}  {second}\n"),
        None => format!("  {name}\n"),
    };
    left.iter().enumerate().map(row).collect()
}

/// A number with its noun, such as 1 file or 2 files.
pub fn count(number: usize, noun: &str) -> String {
    let ending = if number == 1 { "" } else { "s" };
    format!("{number} {noun}{ending}")
}

/// A unified diff with its added lines in green and its removed ones in red.
pub fn colored_diff(diff: &str) -> String {
    let line = |line: &str| {
        let color = match line.chars().next() {
            Some('+') => AnsiColor::Green,
            Some('-') => AnsiColor::Red,
            _ => return format!("{line}\n"),
        };
        let style = Style::new().fg_color(Some(color.into()));
        format!("{style}{line}{style:#}\n")
    };
    diff.lines().map(line).collect()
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
