//! The words that carry the voice of the tool, in one place. A command that finished what it was asked says
//! so with [`done`]; a hard error is stated plainly, with its hint (see the `muslim-voice` skill).

use super::style::SUCCESS;

/// The thanks said once a task went well, after it happened.
const THANKS: &str = "Alhamdulillah";

/// One line for what went well: the thanks, then the sentence.
pub(crate) fn done(sentence: &str) -> String {
    format!(
        "{}{THANKS}{}, {sentence}",
        SUCCESS.render(),
        SUCCESS.render_reset()
    )
}
