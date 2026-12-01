mod pending;

use super::Mode;
use super::keys::motion_for_key;
use crate::app::cursor::Motion;
use crate::event::{
    AppEvent, BufferEvent, FileEvent, Operator, OperatorTarget, RegisterEvent, UndoRedoAction,
};
use crate::types::position::Position;
use crate::{app::modes::EditorMode, event::CursorEvent};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use pending::{PendingKey, Resolution, resolve_pending};

#[derive(Debug, Default)]
pub struct NormalMode {
    pending: PendingKey,
}

impl NormalMode {
    pub fn new() -> Self {
        Self::default()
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

        let has_ctrl = key.modifiers.contains(KeyModifiers::CONTROL);

        if self.pending != PendingKey::None {
            let pending = std::mem::take(&mut self.pending);

            if let KeyCode::Char(ch) = key.code
                && !has_ctrl
            {
                match resolve_pending(pending, ch) {
                    Resolution::Done(events) => return events,
                    Resolution::Continue(next) => {
                        self.pending = next;
                        return vec![];
                    }
                    // Fall through and handle the key as if nothing was pending.
                    Resolution::Cancel => {}
                }
            }
        }

        if let KeyCode::Char(ch) = key.code
            && !has_ctrl
        {
            if let Some(pending) = PendingKey::starter(ch) {
                self.pending = pending;
                return vec![];
            }

            if let Some(motion) = motion_for_key(ch) {
                return vec![AppEvent::Cursor(CursorEvent::Move(motion))];
            }
        }

        let mut events = vec![];

        match key.code {
            KeyCode::Char('v') => events.push(AppEvent::ChangeToMode(EditorMode::Visual)),
            KeyCode::Char('V') => events.push(AppEvent::ChangeToMode(EditorMode::VisualLine)),
            KeyCode::Char('i') => events.push(AppEvent::ChangeToMode(EditorMode::Insert)),
            KeyCode::Char('I') => {
                events.push(AppEvent::Cursor(CursorEvent::Move(Motion::FirstNonBlank)));
                events.push(AppEvent::ChangeToMode(EditorMode::Insert));
            }
            KeyCode::Char('a') => {
                events.push(AppEvent::Cursor(CursorEvent::Move(Motion::Right)));
                events.push(AppEvent::ChangeToMode(EditorMode::Insert));
            }
            KeyCode::Char('A') => {
                events.push(AppEvent::Cursor(CursorEvent::Move(Motion::LineEnd)));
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
            KeyCode::Char('D') => events.push(AppEvent::Operate(
                Operator::Delete,
                OperatorTarget::Motion(Motion::LineEnd),
            )),
            KeyCode::Char('C') if !has_ctrl => events.push(AppEvent::Operate(
                Operator::Change,
                OperatorTarget::Motion(Motion::LineEnd),
            )),
            KeyCode::Char('Y') => {
                events.push(AppEvent::Operate(Operator::Yank, OperatorTarget::Line))
            }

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
            vec![AppEvent::Operate(Operator::Yank, OperatorTarget::Line)]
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

        assert_eq!(
            events,
            vec![AppEvent::Cursor(CursorEvent::Move(Motion::LineStart))]
        );
    }

    #[test]
    fn should_emit_move_word_forward_on_w() {
        let mut mode = NormalMode::new();
        let events = mode.handle_key(key(KeyCode::Char('w')), Position::new(0, 0));

        assert_eq!(
            events,
            vec![AppEvent::Cursor(CursorEvent::Move(Motion::WordForward))]
        );
    }

    #[test]
    fn should_emit_move_big_word_forward_on_uppercase_w() {
        let mut mode = NormalMode::new();
        let events = mode.handle_key(key(KeyCode::Char('W')), Position::new(0, 0));

        assert_eq!(
            events,
            vec![AppEvent::Cursor(CursorEvent::Move(Motion::BigWordForward))]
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
            vec![AppEvent::Operate(Operator::Delete, OperatorTarget::Line)]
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
            vec![AppEvent::Cursor(CursorEvent::Move(Motion::FindForward(
                'x'
            )))]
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
            vec![AppEvent::Cursor(CursorEvent::Move(Motion::FindBackward(
                'o'
            )))]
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
            vec![AppEvent::Cursor(CursorEvent::Move(Motion::TillForward(
                ';'
            )))]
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
        assert_eq!(
            second,
            vec![AppEvent::Cursor(CursorEvent::Move(Motion::FirstLine))]
        );
    }

    #[test]
    fn should_cancel_pending_d_on_other_key() {
        let mut mode = NormalMode::new();

        mode.handle_key(key(KeyCode::Char('d')), Position::new(0, 0));
        let events = mode.handle_key(key(KeyCode::Char('x')), Position::new(0, 0));

        assert_eq!(
            events,
            vec![AppEvent::Buffer(BufferEvent::DeleteForwardChar {
                position: Position::new(0, 0)
            })]
        );
    }

    fn keys(mode: &mut NormalMode, chars: &str) -> Vec<AppEvent> {
        chars
            .chars()
            .map(|ch| mode.handle_key(key(KeyCode::Char(ch)), Position::new(0, 0)))
            .last()
            .unwrap_or_default()
    }

    #[test]
    fn should_emit_operator_with_motion() {
        let mut mode = NormalMode::new();

        assert_eq!(
            keys(&mut mode, "dw"),
            vec![AppEvent::Operate(
                Operator::Delete,
                OperatorTarget::Motion(Motion::WordForward)
            )]
        );
        assert_eq!(
            keys(&mut mode, "c$"),
            vec![AppEvent::Operate(
                Operator::Change,
                OperatorTarget::Motion(Motion::LineEnd)
            )]
        );
        assert_eq!(
            keys(&mut mode, "yj"),
            vec![AppEvent::Operate(
                Operator::Yank,
                OperatorTarget::Motion(Motion::Down)
            )]
        );
    }

    #[test]
    fn should_wait_for_find_char_after_operator() {
        let mut mode = NormalMode::new();

        assert!(keys(&mut mode, "dt").is_empty());
        assert_eq!(
            keys(&mut mode, ")"),
            vec![AppEvent::Operate(
                Operator::Delete,
                OperatorTarget::Motion(Motion::TillForward(')'))
            )]
        );
    }

    #[test]
    fn should_emit_operator_to_first_line_on_dgg() {
        let mut mode = NormalMode::new();

        assert_eq!(
            keys(&mut mode, "dgg"),
            vec![AppEvent::Operate(
                Operator::Delete,
                OperatorTarget::Motion(Motion::FirstLine)
            )]
        );
    }

    #[test]
    fn should_target_line_on_doubled_change() {
        let mut mode = NormalMode::new();

        assert_eq!(
            keys(&mut mode, "cc"),
            vec![AppEvent::Operate(Operator::Change, OperatorTarget::Line)]
        );
    }

    #[test]
    fn should_map_uppercase_shortcuts_to_operators() {
        let mut mode = NormalMode::new();

        assert_eq!(
            keys(&mut mode, "D"),
            vec![AppEvent::Operate(
                Operator::Delete,
                OperatorTarget::Motion(Motion::LineEnd)
            )]
        );
        assert_eq!(
            keys(&mut mode, "C"),
            vec![AppEvent::Operate(
                Operator::Change,
                OperatorTarget::Motion(Motion::LineEnd)
            )]
        );
        assert_eq!(
            keys(&mut mode, "Y"),
            vec![AppEvent::Operate(Operator::Yank, OperatorTarget::Line)]
        );
    }

    #[test]
    fn should_quit_on_ctrl_c_instead_of_starting_change() {
        let mut mode = NormalMode::new();

        let events = mode.handle_key(
            KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL),
            Position::new(0, 0),
        );

        assert_eq!(events, vec![AppEvent::Quit]);
    }

    #[test]
    fn should_treat_next_char_as_find_target_after_f() {
        let mut mode = NormalMode::new();

        mode.handle_key(key(KeyCode::Char('f')), Position::new(0, 0));
        let events = mode.handle_key(key(KeyCode::Char('j')), Position::new(0, 0));

        assert_eq!(
            events,
            vec![AppEvent::Cursor(CursorEvent::Move(Motion::FindForward(
                'j'
            )))]
        );
    }

    #[test]
    fn should_emit_paragraph_motions_on_braces() {
        let mut mode = NormalMode::new();

        assert_eq!(
            mode.handle_key(key(KeyCode::Char('{')), Position::new(0, 0)),
            vec![AppEvent::Cursor(CursorEvent::Move(
                Motion::ParagraphBackward
            ))]
        );
        assert_eq!(
            mode.handle_key(key(KeyCode::Char('}')), Position::new(0, 0)),
            vec![AppEvent::Cursor(CursorEvent::Move(
                Motion::ParagraphForward
            ))]
        );
    }

    #[test]
    fn should_emit_match_bracket_on_percent() {
        let mut mode = NormalMode::new();

        assert_eq!(
            mode.handle_key(key(KeyCode::Char('%')), Position::new(0, 0)),
            vec![AppEvent::Cursor(CursorEvent::Move(Motion::MatchBracket))]
        );
    }

    #[test]
    fn should_emit_move_to_line_end_on_dollar() {
        let mut mode = NormalMode::new();

        assert_eq!(
            mode.handle_key(key(KeyCode::Char('$')), Position::new(1, 2)),
            vec![AppEvent::Cursor(CursorEvent::Move(Motion::LineEnd))]
        );
    }

    #[test]
    fn should_emit_move_to_first_non_blank_on_caret() {
        let mut mode = NormalMode::new();

        assert_eq!(
            mode.handle_key(key(KeyCode::Char('^')), Position::new(1, 2)),
            vec![AppEvent::Cursor(CursorEvent::Move(Motion::FirstNonBlank))]
        );
    }

    #[test]
    fn should_emit_move_to_last_line_on_uppercase_g() {
        let mut mode = NormalMode::new();

        assert_eq!(
            mode.handle_key(key(KeyCode::Char('G')), Position::new(1, 2)),
            vec![AppEvent::Cursor(CursorEvent::Move(Motion::LastLine))]
        );
    }

    #[test]
    fn should_emit_move_word_backward_on_b() {
        let mut mode = NormalMode::new();

        assert_eq!(
            mode.handle_key(key(KeyCode::Char('b')), Position::new(1, 2)),
            vec![AppEvent::Cursor(CursorEvent::Move(Motion::WordBackward))]
        );
    }

    #[test]
    fn should_emit_move_word_end_on_e() {
        let mut mode = NormalMode::new();

        assert_eq!(
            mode.handle_key(key(KeyCode::Char('e')), Position::new(1, 2)),
            vec![AppEvent::Cursor(CursorEvent::Move(Motion::WordEnd))]
        );
    }

    #[test]
    fn should_emit_move_big_word_backward_on_uppercase_b() {
        let mut mode = NormalMode::new();

        assert_eq!(
            mode.handle_key(key(KeyCode::Char('B')), Position::new(1, 2)),
            vec![AppEvent::Cursor(CursorEvent::Move(Motion::BigWordBackward))]
        );
    }

    #[test]
    fn should_emit_move_big_word_end_on_uppercase_e() {
        let mut mode = NormalMode::new();

        assert_eq!(
            mode.handle_key(key(KeyCode::Char('E')), Position::new(1, 2)),
            vec![AppEvent::Cursor(CursorEvent::Move(Motion::BigWordEnd))]
        );
    }

    #[test]
    fn should_emit_move_left_on_h() {
        let mut mode = NormalMode::new();

        assert_eq!(
            mode.handle_key(key(KeyCode::Char('h')), Position::new(1, 2)),
            vec![AppEvent::Cursor(CursorEvent::Move(Motion::Left))]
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
                AppEvent::Cursor(CursorEvent::Move(Motion::FirstNonBlank)),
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
                AppEvent::Cursor(CursorEvent::Move(Motion::LineEnd)),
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
            vec![AppEvent::Cursor(CursorEvent::Move(Motion::TillBackward(
                'b'
            )))]
        );
    }
}
