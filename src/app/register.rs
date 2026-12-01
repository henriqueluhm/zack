//! Yank register for `y` / `p` / `P`.
//!
//! The register remembers whether its text came from whole lines or from a span
//! of characters, because the two paste differently: lines go below/above the
//! cursor line, characters go after/before the cursor.

use crate::app::buffer::Buffer;
use crate::types::position::Position;
use crate::types::range::{Range, RangeKind};

/// Describes register operations routed through the app event loop.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RegisterEvent {
    /// Paste register contents after the cursor (`p`).
    PasteAfter { cursor: Position },
    /// Paste register contents before the cursor (`P`).
    PasteBefore { cursor: Position },
}

/// Yanked text together with how it should be pasted.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Yanked {
    text: String,
    kind: RangeKind,
}

/// Internal yank buffer. Empty until the first yank.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Register {
    content: Option<Yanked>,
}

impl Register {
    pub fn new() -> Self {
        Self::default()
    }

    /// Stores the text `range` covers. Yanking nothing keeps the previous content.
    pub fn yank(&mut self, buffer: &Buffer, range: &Range) {
        let text = buffer.text_in(range);

        if !text.is_empty() {
            self.content = Some(Yanked {
                text,
                kind: range.kind(),
            });
        }
    }

    /// Text and insert position for `p`.
    ///
    /// Lines go below the cursor line; characters go right after the cursor.
    pub fn paste_after(&self, buffer: &Buffer, cursor: Position) -> Option<(String, Position)> {
        let yanked = self.content.as_ref()?;

        Some(match yanked.kind {
            RangeKind::Linewise => {
                let is_last_line = cursor.line() + 1 >= buffer.len_lines();

                if is_last_line {
                    let end = buffer.max_visible_col(&Position::new(cursor.line(), 0));
                    // Without a trailing newline the pasted lines would be glued onto
                    // the last line, so start a fresh one.
                    let text = if buffer.ends_with_newline() {
                        yanked.text.clone()
                    } else {
                        format!("\n{}", yanked.text)
                    };

                    (text, Position::new(cursor.line(), end))
                } else {
                    (yanked.text.clone(), Position::new(cursor.line() + 1, 0))
                }
            }
            RangeKind::Charwise => {
                let max_col = buffer.max_visible_col(&cursor);

                (
                    yanked.text.clone(),
                    Position::new(cursor.line(), (cursor.col() + 1).min(max_col)),
                )
            }
        })
    }

    /// Text and insert position for `P`.
    ///
    /// Lines go above the cursor line; characters go at the cursor.
    pub fn paste_before(&self, cursor: Position) -> Option<(String, Position)> {
        let yanked = self.content.as_ref()?;

        Some(match yanked.kind {
            RangeKind::Linewise => (yanked.text.clone(), Position::new(cursor.line(), 0)),
            RangeKind::Charwise => (yanked.text.clone(), cursor),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::buffer::Buffer;

    fn buffer(text: &str) -> Buffer {
        Buffer::new(text.to_string())
    }

    #[test]
    fn should_store_line_text_on_yank_line() {
        let buf = buffer("alpha\nbeta\ngamma");
        let mut register = Register::new();

        register.yank(&buf, &Range::line(1));

        let (text, _) = register
            .paste_after(&buf, Position::new(0, 0))
            .expect("yanked line");
        assert_eq!(text, "beta\n");
    }

    #[test]
    fn should_prepare_paste_below_current_line() {
        let buf = buffer("alpha\nbeta\ngamma");
        let mut register = Register::new();
        register.yank(&buf, &Range::line(1));

        let (text, position) = register
            .paste_after(&buf, Position::new(0, 0))
            .expect("paste after");

        assert_eq!(text, "beta\n");
        assert_eq!(position, Position::new(1, 0));
    }

    #[test]
    fn should_prepare_paste_below_last_line() {
        let buf = buffer("alpha\nbeta\ngamma");
        let mut register = Register::new();
        register.yank(&buf, &Range::line(1));

        let (text, position) = register
            .paste_after(&buf, Position::new(2, 0))
            .expect("paste after last line");

        assert_eq!(text, "\nbeta\n");
        assert_eq!(position, Position::new(2, 5));
    }

    #[test]
    fn should_prepare_paste_above_current_line() {
        let buf = buffer("alpha\nbeta\ngamma");
        let mut register = Register::new();
        register.yank(&buf, &Range::line(1));

        let (text, position) = register
            .paste_before(Position::new(2, 0))
            .expect("paste before");

        assert_eq!(text, "beta\n");
        assert_eq!(position, Position::new(2, 0));
    }

    #[test]
    fn should_return_none_when_pasting_empty_register() {
        let buf = buffer("hello");
        let register = Register::new();

        assert!(register.paste_after(&buf, Position::new(0, 0)).is_none());
        assert!(register.paste_before(Position::new(0, 0)).is_none());
    }

    fn charwise(start: Position, end: Position) -> Range {
        Range::new(start, end, RangeKind::Charwise)
    }

    #[test]
    fn should_paste_charwise_text_after_cursor() {
        let buf = buffer("foo bar");
        let mut register = Register::new();
        register.yank(&buf, &charwise(Position::new(0, 0), Position::new(0, 3)));

        let (text, position) = register
            .paste_after(&buf, Position::new(0, 4))
            .expect("paste after");

        assert_eq!(text, "foo");
        assert_eq!(position, Position::new(0, 5));
    }

    #[test]
    fn should_paste_charwise_text_at_cursor_on_paste_before() {
        let buf = buffer("foo bar");
        let mut register = Register::new();
        register.yank(&buf, &charwise(Position::new(0, 4), Position::new(0, 7)));

        let (text, position) = register
            .paste_before(Position::new(0, 0))
            .expect("paste before");

        assert_eq!(text, "bar");
        assert_eq!(position, Position::new(0, 0));
    }

    #[test]
    fn should_clamp_charwise_paste_after_on_empty_line() {
        let buf = buffer("abc\n");
        let mut register = Register::new();
        register.yank(&buf, &charwise(Position::new(0, 0), Position::new(0, 1)));

        let (_, position) = register
            .paste_after(&buf, Position::new(1, 0))
            .expect("paste after");

        assert_eq!(position, Position::new(1, 0));
    }

    #[test]
    fn should_keep_previous_content_when_yanking_empty_range() {
        let buf = buffer("abc");
        let mut register = Register::new();
        register.yank(&buf, &charwise(Position::new(0, 0), Position::new(0, 2)));

        register.yank(&buf, &charwise(Position::new(0, 1), Position::new(0, 1)));

        let (text, _) = register
            .paste_before(Position::new(0, 0))
            .expect("previous yank kept");
        assert_eq!(text, "ab");
    }
}
