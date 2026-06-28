use super::Mode;
use crate::event::{AppEvent, BufferEvent, FileEvent};
use crate::types::position::Position;
use crate::{app::modes::EditorMode, event::CursorEvent};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum PendingKey {
    #[default]
    None,
    G,
    D,
    FindForward,
    FindBackward,
    TillForward,
    TillBackward,
}

#[derive(Debug, Default)]
pub struct NormalMode {
    pending: PendingKey,
}

impl NormalMode {
    pub fn new() -> Self {
        Self::default()
    }

    fn clear_pending(&mut self) {
        self.pending = PendingKey::None;
    }
}

impl Mode for NormalMode {
    fn get_mode_label(&self) -> &'static str {
        "normal"
    }

    fn get_current_mode(&self) -> EditorMode {
        EditorMode::Normal
    }

    fn handle_key(&mut self, key: KeyEvent, cursor: Position) -> Vec<AppEvent> {
        if let KeyCode::Char(ch) = key.code {
            match self.pending {
                PendingKey::G if ch == 'g' => {
                    self.clear_pending();
                    return vec![AppEvent::Cursor(CursorEvent::MoveToFirstLine)];
                }
                PendingKey::D if ch == 'd' => {
                    self.clear_pending();
                    return vec![AppEvent::Buffer(BufferEvent::DeleteLine {
                        line: cursor.line,
                    })];
                }
                PendingKey::FindForward => {
                    self.clear_pending();
                    return vec![AppEvent::Cursor(CursorEvent::FindForward(ch))];
                }
                PendingKey::FindBackward => {
                    self.clear_pending();
                    return vec![AppEvent::Cursor(CursorEvent::FindBackward(ch))];
                }
                PendingKey::TillForward => {
                    self.clear_pending();
                    return vec![AppEvent::Cursor(CursorEvent::TillForward(ch))];
                }
                PendingKey::TillBackward => {
                    self.clear_pending();
                    return vec![AppEvent::Cursor(CursorEvent::TillBackward(ch))];
                }
                _ => {}
            }
        }

        if self.pending != PendingKey::None {
            self.clear_pending();
        }

        let mut events = vec![];

        match key.code {
            KeyCode::Char('g') => {
                self.pending = PendingKey::G;
                return events;
            }
            KeyCode::Char('d') => {
                self.pending = PendingKey::D;
                return events;
            }
            KeyCode::Char('f') => {
                self.pending = PendingKey::FindForward;
                return events;
            }
            KeyCode::Char('F') => {
                self.pending = PendingKey::FindBackward;
                return events;
            }
            KeyCode::Char('t') => {
                self.pending = PendingKey::TillForward;
                return events;
            }
            KeyCode::Char('T') => {
                self.pending = PendingKey::TillBackward;
                return events;
            }
            KeyCode::Char('v') => events.push(AppEvent::ChangeToMode(EditorMode::Visual)),
            KeyCode::Char('i') => events.push(AppEvent::ChangeToMode(EditorMode::Insert)),
            KeyCode::Char('a') => {
                events.push(AppEvent::Cursor(CursorEvent::MoveRight));
                events.push(AppEvent::ChangeToMode(EditorMode::Insert));
            }
            KeyCode::Char('o') => {
                events.push(AppEvent::Buffer(BufferEvent::OpenLineBelow {
                    line: cursor.line,
                }));
                events.push(AppEvent::ChangeToMode(EditorMode::Insert));
            }
            KeyCode::Char('O') => {
                events.push(AppEvent::Buffer(BufferEvent::OpenLineAbove {
                    line: cursor.line,
                }));
                events.push(AppEvent::ChangeToMode(EditorMode::Insert));
            }
            KeyCode::Char('h') => events.push(AppEvent::Cursor(CursorEvent::MoveLeft)),
            KeyCode::Char('l') => events.push(AppEvent::Cursor(CursorEvent::MoveRight)),
            KeyCode::Char('j') => events.push(AppEvent::Cursor(CursorEvent::MoveDown)),
            KeyCode::Char('k') => events.push(AppEvent::Cursor(CursorEvent::MoveUp)),
            KeyCode::Char('w') => events.push(AppEvent::Cursor(CursorEvent::MoveWordForward)),
            KeyCode::Char('b') => events.push(AppEvent::Cursor(CursorEvent::MoveWordBackward)),
            KeyCode::Char('e') => events.push(AppEvent::Cursor(CursorEvent::MoveWordEnd)),
            KeyCode::Char('W') => events.push(AppEvent::Cursor(CursorEvent::MoveBigWordForward)),
            KeyCode::Char('B') => events.push(AppEvent::Cursor(CursorEvent::MoveBigWordBackward)),
            KeyCode::Char('E') => events.push(AppEvent::Cursor(CursorEvent::MoveBigWordEnd)),
            KeyCode::Char('x') => events.push(AppEvent::Buffer(BufferEvent::DeleteForwardChar {
                position: cursor,
            })),
            KeyCode::Char('u') => events.push(AppEvent::Buffer(BufferEvent::Undo)),
            KeyCode::Char('r') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                events.push(AppEvent::Buffer(BufferEvent::Redo));
            }
            KeyCode::Char('0') => events.push(AppEvent::Cursor(CursorEvent::MoveToLineStart)),
            KeyCode::Char('$') => events.push(AppEvent::Cursor(CursorEvent::MoveToLineEnd)),
            KeyCode::Char('^') => events.push(AppEvent::Cursor(CursorEvent::MoveToFirstNonBlank)),
            KeyCode::Char('G') => events.push(AppEvent::Cursor(CursorEvent::MoveToLastLine)),
            KeyCode::Char('{') => events.push(AppEvent::Cursor(CursorEvent::MoveParagraphBackward)),
            KeyCode::Char('}') => events.push(AppEvent::Cursor(CursorEvent::MoveParagraphForward)),
            KeyCode::Char('%') => events.push(AppEvent::Cursor(CursorEvent::MatchBracket)),

            KeyCode::Char('s') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                events.push(AppEvent::File(FileEvent::Save));
            }

            KeyCode::Char('q') | KeyCode::Esc => events.push(AppEvent::Quit),
            KeyCode::Char('c' | 'C') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                events.push(AppEvent::Quit);
            }

            _ => {}
        }

        events
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

    fn key(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::NONE)
    }

    fn char_key(ch: char) -> KeyEvent {
        KeyEvent::new(KeyCode::Char(ch), KeyModifiers::NONE)
    }

    #[test]
    fn should_emit_move_to_line_start_on_zero() {
        let mut mode = NormalMode::new();
        let events = mode.handle_key(key(KeyCode::Char('0')), Position::new(0, 5));

        assert_eq!(events, vec![AppEvent::Cursor(CursorEvent::MoveToLineStart)]);
    }

    #[test]
    fn should_emit_move_word_forward_on_w() {
        let mut mode = NormalMode::new();
        let events = mode.handle_key(key(KeyCode::Char('w')), Position::new(0, 0));

        assert_eq!(events, vec![AppEvent::Cursor(CursorEvent::MoveWordForward)]);
    }

    #[test]
    fn should_emit_move_big_word_forward_on_uppercase_w() {
        let mut mode = NormalMode::new();
        let events = mode.handle_key(key(KeyCode::Char('W')), Position::new(0, 0));

        assert_eq!(
            events,
            vec![AppEvent::Cursor(CursorEvent::MoveBigWordForward)]
        );
    }

    #[test]
    fn should_emit_redo_on_ctrl_r() {
        let mut mode = NormalMode::new();

        assert_eq!(
            mode.handle_key(
                KeyEvent::new(KeyCode::Char('r'), KeyModifiers::CONTROL),
                Position::new(0, 0),
            ),
            vec![AppEvent::Buffer(BufferEvent::Redo)]
        );
    }

    #[test]
    fn should_open_line_below_and_enter_insert_mode_on_o() {
        let mut mode = NormalMode::new();

        assert_eq!(
            mode.handle_key(key(KeyCode::Char('o')), Position::new(0, 2)),
            vec![
                AppEvent::Buffer(BufferEvent::OpenLineBelow { line: 0 }),
                AppEvent::ChangeToMode(EditorMode::Insert),
            ]
        );
    }

    #[test]
    fn should_open_line_above_and_enter_insert_mode_on_uppercase_o() {
        let mut mode = NormalMode::new();

        assert_eq!(
            mode.handle_key(key(KeyCode::Char('O')), Position::new(1, 0)),
            vec![
                AppEvent::Buffer(BufferEvent::OpenLineAbove { line: 1 }),
                AppEvent::ChangeToMode(EditorMode::Insert),
            ]
        );
    }

    #[test]
    fn should_emit_undo_on_u() {
        let mut mode = NormalMode::new();

        assert_eq!(
            mode.handle_key(key(KeyCode::Char('u')), Position::new(0, 0)),
            vec![AppEvent::Buffer(BufferEvent::Undo)]
        );
    }

    #[test]
    fn should_emit_delete_forward_char_on_x() {
        let mut mode = NormalMode::new();
        let pos = Position::new(0, 2);
        let events = mode.handle_key(key(KeyCode::Char('x')), pos);

        assert_eq!(
            events,
            vec![AppEvent::Buffer(BufferEvent::DeleteForwardChar {
                position: pos
            })]
        );
    }

    #[test]
    fn should_emit_delete_line_on_double_d() {
        let mut mode = NormalMode::new();
        let pos = Position::new(1, 0);

        assert!(mode.handle_key(key(KeyCode::Char('d')), pos).is_empty());

        let events = mode.handle_key(key(KeyCode::Char('d')), pos);
        assert_eq!(
            events,
            vec![AppEvent::Buffer(BufferEvent::DeleteLine { line: 1 })]
        );
    }

    #[test]
    fn should_emit_find_forward_after_f_and_char() {
        let mut mode = NormalMode::new();
        let pos = Position::new(0, 0);

        assert!(mode.handle_key(key(KeyCode::Char('f')), pos).is_empty());

        let events = mode.handle_key(char_key('x'), pos);
        assert_eq!(
            events,
            vec![AppEvent::Cursor(CursorEvent::FindForward('x'))]
        );
    }

    #[test]
    fn should_emit_find_backward_after_uppercase_f_and_char() {
        let mut mode = NormalMode::new();
        let pos = Position::new(0, 5);

        mode.handle_key(key(KeyCode::Char('F')), pos);
        let events = mode.handle_key(char_key('o'), pos);

        assert_eq!(
            events,
            vec![AppEvent::Cursor(CursorEvent::FindBackward('o'))]
        );
    }

    #[test]
    fn should_emit_till_forward_after_t_and_char() {
        let mut mode = NormalMode::new();
        let pos = Position::new(0, 0);

        mode.handle_key(key(KeyCode::Char('t')), pos);
        let events = mode.handle_key(char_key(';'), pos);

        assert_eq!(
            events,
            vec![AppEvent::Cursor(CursorEvent::TillForward(';'))]
        );
    }

    #[test]
    fn should_emit_move_to_first_line_on_double_g() {
        let mut mode = NormalMode::new();

        assert!(
            mode.handle_key(key(KeyCode::Char('g')), Position::new(2, 3))
                .is_empty()
        );

        let second = mode.handle_key(key(KeyCode::Char('g')), Position::new(2, 3));
        assert_eq!(second, vec![AppEvent::Cursor(CursorEvent::MoveToFirstLine)]);
    }

    #[test]
    fn should_cancel_pending_d_on_other_key() {
        let mut mode = NormalMode::new();

        mode.handle_key(key(KeyCode::Char('d')), Position::new(0, 0));
        let events = mode.handle_key(key(KeyCode::Char('j')), Position::new(0, 0));

        assert_eq!(events, vec![AppEvent::Cursor(CursorEvent::MoveDown)]);
    }

    #[test]
    fn should_treat_next_char_as_find_target_after_f() {
        let mut mode = NormalMode::new();

        mode.handle_key(key(KeyCode::Char('f')), Position::new(0, 0));
        let events = mode.handle_key(key(KeyCode::Char('j')), Position::new(0, 0));

        assert_eq!(
            events,
            vec![AppEvent::Cursor(CursorEvent::FindForward('j'))]
        );
    }

    #[test]
    fn should_emit_paragraph_motions_on_braces() {
        let mut mode = NormalMode::new();

        assert_eq!(
            mode.handle_key(key(KeyCode::Char('{')), Position::new(0, 0)),
            vec![AppEvent::Cursor(CursorEvent::MoveParagraphBackward)]
        );
        assert_eq!(
            mode.handle_key(key(KeyCode::Char('}')), Position::new(0, 0)),
            vec![AppEvent::Cursor(CursorEvent::MoveParagraphForward)]
        );
    }

    #[test]
    fn should_emit_match_bracket_on_percent() {
        let mut mode = NormalMode::new();

        assert_eq!(
            mode.handle_key(key(KeyCode::Char('%')), Position::new(0, 0)),
            vec![AppEvent::Cursor(CursorEvent::MatchBracket)]
        );
    }

    #[test]
    fn should_emit_remaining_motion_and_mode_keys() {
        let mut mode = NormalMode::new();
        let pos = Position::new(1, 2);

        assert_eq!(
            mode.handle_key(key(KeyCode::Char('$')), pos),
            vec![AppEvent::Cursor(CursorEvent::MoveToLineEnd)]
        );
        assert_eq!(
            mode.handle_key(key(KeyCode::Char('^')), pos),
            vec![AppEvent::Cursor(CursorEvent::MoveToFirstNonBlank)]
        );
        assert_eq!(
            mode.handle_key(key(KeyCode::Char('G')), pos),
            vec![AppEvent::Cursor(CursorEvent::MoveToLastLine)]
        );
        assert_eq!(
            mode.handle_key(key(KeyCode::Char('b')), pos),
            vec![AppEvent::Cursor(CursorEvent::MoveWordBackward)]
        );
        assert_eq!(
            mode.handle_key(key(KeyCode::Char('e')), pos),
            vec![AppEvent::Cursor(CursorEvent::MoveWordEnd)]
        );
        assert_eq!(
            mode.handle_key(key(KeyCode::Char('B')), pos),
            vec![AppEvent::Cursor(CursorEvent::MoveBigWordBackward)]
        );
        assert_eq!(
            mode.handle_key(key(KeyCode::Char('E')), pos),
            vec![AppEvent::Cursor(CursorEvent::MoveBigWordEnd)]
        );
        assert_eq!(
            mode.handle_key(key(KeyCode::Char('h')), pos),
            vec![AppEvent::Cursor(CursorEvent::MoveLeft)]
        );
        assert_eq!(
            mode.handle_key(key(KeyCode::Char('i')), pos),
            vec![AppEvent::ChangeToMode(EditorMode::Insert)]
        );
        assert_eq!(
            mode.handle_key(
                KeyEvent::new(KeyCode::Char('s'), KeyModifiers::CONTROL),
                pos,
            ),
            vec![AppEvent::File(FileEvent::Save)]
        );
    }

    #[test]
    fn should_emit_till_backward_after_uppercase_t_and_char() {
        let mut mode = NormalMode::new();
        let pos = Position::new(0, 6);

        mode.handle_key(key(KeyCode::Char('T')), pos);
        let events = mode.handle_key(char_key('b'), pos);

        assert_eq!(
            events,
            vec![AppEvent::Cursor(CursorEvent::TillBackward('b'))]
        );
    }
}
