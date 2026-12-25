//! Questions in the terminal.

use std::io::{self, IsTerminal};

use clap::ValueEnum;
use cliclack::{Theme, ThemeState};

/// The look that cliclack gives every question.
struct Plain;

/// Shows what each choice means, and not only the current one. The last line names the keys.
struct Choices;

impl Theme for Plain {}

impl Theme for Choices {
    fn checkbox_item(&self, state: &ThemeState, selected: bool, active: bool, label: &str, hint: &str) -> String {
        let item = Plain.checkbox_item(state, selected, active, label, "");
        match state {
            ThemeState::Active | ThemeState::Error(_) => {
                format!("{item}{}", self.placeholder_style(state).apply_to(hint))
            }
            ThemeState::Submit | ThemeState::Cancel => item,
        }
    }

    fn format_footer_with_message(&self, state: &ThemeState, message: &str) -> String {
        let message = match state {
            ThemeState::Active => "space to pick, enter to continue",
            _ => message,
        };
        Plain.format_footer_with_message(state, message)
    }
}

/// Whether there is someone to ask. The questions go to standard error.
pub fn has_terminal() -> bool {
    io::stdin().is_terminal() && io::stderr().is_terminal()
}

/// Let someone pick any number of choices, some of which are picked already. The error is Interrupted after Ctrl-C or
/// Escape.
pub fn pick<T: ValueEnum + Eq>(question: &str, title: fn(&T) -> String, picked: &[T]) -> io::Result<Vec<T>> {
    let choices = T::value_variants();
    let width = choices
        .iter()
        .map(|choice| title(choice).len())
        .max()
        .unwrap_or_default();
    let mut question = cliclack::multiselect(question)
        .required(false)
        .initial_values(picked.to_vec());
    for choice in choices {
        let title = title(choice);
        let value = choice.to_possible_value();
        let help = value.as_ref().and_then(|value| value.get_help());
        // This puts what the choices mean below each other.
        let gap = " ".repeat(width - title.len() + 1);
        let hint = help.map(|help| format!("{gap}{help}")).unwrap_or_default();
        question = question.item(choice.clone(), title, hint);
    }
    cliclack::set_theme(Choices);
    let answer = question.interact();
    cliclack::reset_theme();
    answer
}
