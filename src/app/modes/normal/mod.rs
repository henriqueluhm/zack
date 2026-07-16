mod pending;

use super::Mode;
use crate::event::{AppEvent, BufferEvent, FileEvent, RegisterEvent, UndoRedoAction};
use crate::types::position::Position;
use crate::{app::modes::EditorMode, event::CursorEvent};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use pending::{PendingKey, resolve_pending};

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
        if key.modifiers.contains(KeyModifiers::CONTROL) {
            match key.code {
                KeyCode::Char('d') => {
                    return vec![AppEvent::Cursor(CursorEvent::HalfPageDown)];
                }
                KeyCode::Char('u') => {
                    return vec![AppEvent::Cursor(CursorEvent::HalfPageUp)];
                }
                _ => {}
            }
        }

        if let KeyCode::Char(ch) = key.code
            && self.pending != PendingKey::None
            && let Some(events) = resolve_pending(self.pending, ch, cursor)
        {
            self.clear_pending();
            return events;
        }

        if self.pending != PendingKey::None {
            self.clear_pending();
        }

        if let KeyCode::Char(ch) = key.code
            && let Some(pending) = PendingKey::starter(ch)
        {
            self.pending = pending;
            return vec![];
        }

        let mut events = vec![];

        match key.code {
            KeyCode::Char('v') => events.push(AppEvent::ChangeToMode(EditorMode::Visual)),
            KeyCode::Char('i') => events.push(AppEvent::ChangeToMode(EditorMode::Insert)),
            KeyCode::Char('I') => {
                events.push(AppEvent::Cursor(CursorEvent::MoveToFirstNonBlank));
                events.push(AppEvent::ChangeToMode(EditorMode::Insert));
            }
            KeyCode::Char('a') => {
                events.push(AppEvent::Cursor(CursorEvent::MoveRight));
                events.push(AppEvent::ChangeToMode(EditorMode::Insert));
            }
            KeyCode::Char('A') => {
                events.push(AppEvent::Cursor(CursorEvent::MoveToLineEnd));
                events.push(AppEvent::ChangeToMode(EditorMode::Insert));
            }
            KeyCode::Char('o') => {
                events.push(AppEvent::Buffer(BufferEvent::OpenLineBelow {
                    line: cursor.line(),
                }));
                events.push(AppEvent::ChangeToMode(EditorMode::Insert));
            }
            KeyCode::Char('O') => {
                events.push(AppEvent::Buffer(BufferEvent::OpenLineAbove {
                    line: cursor.line(),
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
            KeyCode::Char('p') => {
                events.push(AppEvent::Register(RegisterEvent::PasteAfter { cursor }));
            }
            KeyCode::Char('P') => {
                events.push(AppEvent::Register(RegisterEvent::PasteBefore { cursor }));
            }
            KeyCode::Char('u') => events.push(AppEvent::History(UndoRedoAction::Undo)),
            KeyCode::Char('r') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                events.push(AppEvent::History(UndoRedoAction::Redo));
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
    fn should_emit_yank_line_on_double_y() {
        let mut mode = NormalMode::new();
        let pos = Position::new(1, 0);

        assert!(mode.handle_key(key(KeyCode::Char('y')), pos).is_empty());

        assert_eq!(
            mode.handle_key(key(KeyCode::Char('y')), pos),
            vec![AppEvent::Register(RegisterEvent::YankLine { line: 1 })]
        );
    }

    #[test]
    fn should_emit_paste_after_on_p() {
        let mut mode = NormalMode::new();
        let pos = Position::new(0, 2);

        assert_eq!(
            mode.handle_key(key(KeyCode::Char('p')), pos),
            vec![AppEvent::Register(RegisterEvent::PasteAfter {
                cursor: pos
            })]
        );
    }

    #[test]
    fn should_emit_paste_before_on_uppercase_p() {
        let mut mode = NormalMode::new();
        let pos = Position::new(2, 0);

        assert_eq!(
            mode.handle_key(key(KeyCode::Char('P')), pos),
            vec![AppEvent::Register(RegisterEvent::PasteBefore {
                cursor: pos
            })]
        );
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
            vec![AppEvent::History(UndoRedoAction::Redo)]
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
            vec![AppEvent::History(UndoRedoAction::Undo)]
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
    fn should_emit_move_to_line_end_on_dollar() {
        let mut mode = NormalMode::new();

        assert_eq!(
            mode.handle_key(key(KeyCode::Char('$')), Position::new(1, 2)),
            vec![AppEvent::Cursor(CursorEvent::MoveToLineEnd)]
        );
    }

    #[test]
    fn should_emit_move_to_first_non_blank_on_caret() {
        let mut mode = NormalMode::new();

        assert_eq!(
            mode.handle_key(key(KeyCode::Char('^')), Position::new(1, 2)),
            vec![AppEvent::Cursor(CursorEvent::MoveToFirstNonBlank)]
        );
    }

    #[test]
    fn should_emit_move_to_last_line_on_uppercase_g() {
        let mut mode = NormalMode::new();

        assert_eq!(
            mode.handle_key(key(KeyCode::Char('G')), Position::new(1, 2)),
            vec![AppEvent::Cursor(CursorEvent::MoveToLastLine)]
        );
    }

    #[test]
    fn should_emit_move_word_backward_on_b() {
        let mut mode = NormalMode::new();

        assert_eq!(
            mode.handle_key(key(KeyCode::Char('b')), Position::new(1, 2)),
            vec![AppEvent::Cursor(CursorEvent::MoveWordBackward)]
        );
    }

    #[test]
    fn should_emit_move_word_end_on_e() {
        let mut mode = NormalMode::new();

        assert_eq!(
            mode.handle_key(key(KeyCode::Char('e')), Position::new(1, 2)),
            vec![AppEvent::Cursor(CursorEvent::MoveWordEnd)]
        );
    }

    #[test]
    fn should_emit_move_big_word_backward_on_uppercase_b() {
        let mut mode = NormalMode::new();

        assert_eq!(
            mode.handle_key(key(KeyCode::Char('B')), Position::new(1, 2)),
            vec![AppEvent::Cursor(CursorEvent::MoveBigWordBackward)]
        );
    }

    #[test]
    fn should_emit_move_big_word_end_on_uppercase_e() {
        let mut mode = NormalMode::new();

        assert_eq!(
            mode.handle_key(key(KeyCode::Char('E')), Position::new(1, 2)),
            vec![AppEvent::Cursor(CursorEvent::MoveBigWordEnd)]
        );
    }

    #[test]
    fn should_emit_move_left_on_h() {
        let mut mode = NormalMode::new();

        assert_eq!(
            mode.handle_key(key(KeyCode::Char('h')), Position::new(1, 2)),
            vec![AppEvent::Cursor(CursorEvent::MoveLeft)]
        );
    }

    #[test]
    fn should_emit_insert_mode_on_i() {
        let mut mode = NormalMode::new();

        assert_eq!(
            mode.handle_key(key(KeyCode::Char('i')), Position::new(1, 2)),
            vec![AppEvent::ChangeToMode(EditorMode::Insert)]
        );
    }

    #[test]
    fn should_emit_move_to_first_non_blank_and_insert_mode_on_uppercase_i() {
        let mut mode = NormalMode::new();

        assert_eq!(
            mode.handle_key(key(KeyCode::Char('I')), Position::new(1, 4)),
            vec![
                AppEvent::Cursor(CursorEvent::MoveToFirstNonBlank),
                AppEvent::ChangeToMode(EditorMode::Insert),
            ]
        );
    }

    #[test]
    fn should_emit_move_to_line_end_and_insert_mode_on_uppercase_a() {
        let mut mode = NormalMode::new();

        assert_eq!(
            mode.handle_key(key(KeyCode::Char('A')), Position::new(1, 2)),
            vec![
                AppEvent::Cursor(CursorEvent::MoveToLineEnd),
                AppEvent::ChangeToMode(EditorMode::Insert),
            ]
        );
    }

    #[test]
    fn should_emit_scroll_line_center_on_double_z() {
        let mut mode = NormalMode::new();

        assert!(
            mode.handle_key(key(KeyCode::Char('z')), Position::new(10, 0))
                .is_empty()
        );

        assert_eq!(
            mode.handle_key(key(KeyCode::Char('z')), Position::new(10, 0)),
            vec![AppEvent::Cursor(CursorEvent::ScrollLineCenter)]
        );
    }

    #[test]
    fn should_emit_scroll_line_top_on_zt() {
        let mut mode = NormalMode::new();

        mode.handle_key(key(KeyCode::Char('z')), Position::new(10, 0));

        assert_eq!(
            mode.handle_key(key(KeyCode::Char('t')), Position::new(10, 0)),
            vec![AppEvent::Cursor(CursorEvent::ScrollLineTop)]
        );
    }

    #[test]
    fn should_emit_scroll_line_bottom_on_zb() {
        let mut mode = NormalMode::new();

        mode.handle_key(key(KeyCode::Char('z')), Position::new(10, 0));

        assert_eq!(
            mode.handle_key(key(KeyCode::Char('b')), Position::new(10, 0)),
            vec![AppEvent::Cursor(CursorEvent::ScrollLineBottom)]
        );
    }

    #[test]
    fn should_emit_save_on_ctrl_s() {
        let mut mode = NormalMode::new();

        assert_eq!(
            mode.handle_key(
                KeyEvent::new(KeyCode::Char('s'), KeyModifiers::CONTROL),
                Position::new(1, 2),
            ),
            vec![AppEvent::File(FileEvent::Save)]
        );
    }

    #[test]
    fn should_emit_half_page_down_on_ctrl_d() {
        let mut mode = NormalMode::new();

        assert_eq!(
            mode.handle_key(
                KeyEvent::new(KeyCode::Char('d'), KeyModifiers::CONTROL),
                Position::new(0, 0),
            ),
            vec![AppEvent::Cursor(CursorEvent::HalfPageDown)]
        );
    }

    #[test]
    fn should_emit_half_page_up_on_ctrl_u() {
        let mut mode = NormalMode::new();

        assert_eq!(
            mode.handle_key(
                KeyEvent::new(KeyCode::Char('u'), KeyModifiers::CONTROL),
                Position::new(0, 0),
            ),
            vec![AppEvent::Cursor(CursorEvent::HalfPageUp)]
        );
    }

    #[test]
    fn should_emit_undo_on_plain_u_without_control() {
        let mut mode = NormalMode::new();

        assert_eq!(
            mode.handle_key(key(KeyCode::Char('u')), Position::new(0, 0)),
            vec![AppEvent::History(UndoRedoAction::Undo)]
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
