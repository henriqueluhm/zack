//! Visual mode (`v`) and visual line mode (`V`).
//!
//! The selection runs from a fixed anchor (where visual mode started) to the
//! cursor. Motions move the cursor; operators act on the selection and return to
//! normal mode.

use super::Mode;
use super::keys::{FindKind, motion_for_key};
use crate::app::cursor::Motion;
use crate::event::{AppEvent, CursorEvent, Operator, OperatorTarget};
use crate::types::range::{Range, RangeKind};
use crate::{app::modes::EditorMode, types::position::Position};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

/// Keys in visual mode that wait for one more key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum VisualPending {
    /// `g`, waiting for `g`.
    G,
    /// `f`/`F`/`t`/`T`, waiting for the character.
    Find(FindKind),
}

#[derive(Debug)]
pub struct VisualMode {
    anchor: Position,
    kind: RangeKind,
    pending: Option<VisualPending>,
}

impl VisualMode {
    /// Starts a selection anchored at `anchor`. `Linewise` is `V`.
    pub fn new(anchor: Position, kind: RangeKind) -> Self {
        Self {
            anchor,
            kind,
            pending: None,
        }
    }

    fn operate(&self, operator: Operator, cursor: Position) -> Vec<AppEvent> {
        let Some(selection) = self.selection(cursor) else {
            return vec![];
        };

        // The queue is LIFO: leave visual mode first, so `c` can then switch to
        // Insert mode without being overridden.
        vec![
            AppEvent::Operate(operator, OperatorTarget::Selection(selection)),
            AppEvent::ChangeToMode(EditorMode::Normal),
        ]
    }

    /// `v` in charwise or `V` in linewise leaves visual mode; the other key
    /// switches kind and keeps the anchor.
    fn toggle(&mut self, kind: RangeKind) -> Vec<AppEvent> {
        if self.kind == kind {
            vec![AppEvent::ChangeToMode(EditorMode::Normal)]
        } else {
            self.kind = kind;
            vec![]
        }
    }
}

impl Mode for VisualMode {
    fn get_mode_label(&self) -> &'static str {
        match self.kind {
            RangeKind::Charwise => "visual",
            RangeKind::Linewise => "visual line",
        }
    }

    fn get_current_mode(&self) -> EditorMode {
        match self.kind {
            RangeKind::Charwise => EditorMode::Visual,
            RangeKind::Linewise => EditorMode::VisualLine,
        }
    }

    fn selection(&self, cursor: Position) -> Option<Range> {
        Some(match self.kind {
            RangeKind::Linewise => Range::new(self.anchor, cursor, RangeKind::Linewise),
            RangeKind::Charwise => {
                // Both ends are selected, so extend the later one past its character.
                let (start, end) = if self.anchor <= cursor {
                    (self.anchor, cursor)
                } else {
                    (cursor, self.anchor)
                };

                Range::new(
                    start,
                    Position::new(end.line(), end.col() + 1),
                    RangeKind::Charwise,
                )
            }
        })
    }

    fn handle_key(&mut self, key: KeyEvent, cursor: Position) -> Vec<AppEvent> {
        let move_to = |motion| vec![AppEvent::Cursor(CursorEvent::Move(motion))];

        if key.modifiers.contains(KeyModifiers::CONTROL) {
            self.pending = None;

            return match key.code {
                KeyCode::Char('d') => vec![AppEvent::Cursor(CursorEvent::HalfPageDown)],
                KeyCode::Char('u') => vec![AppEvent::Cursor(CursorEvent::HalfPageUp)],
                KeyCode::Char('c') => vec![AppEvent::ChangeToMode(EditorMode::Normal)],
                _ => vec![],
            };
        }

        let KeyCode::Char(ch) = key.code else {
            self.pending = None;

            return match key.code {
                KeyCode::Esc => vec![AppEvent::ChangeToMode(EditorMode::Normal)],
                _ => vec![],
            };
        };

        match self.pending.take() {
            Some(VisualPending::G) if ch == 'g' => return move_to(Motion::FirstLine),
            Some(VisualPending::Find(kind)) => return move_to(kind.motion(ch)),
            // Anything else cancels `g` and is handled as a fresh key.
            Some(VisualPending::G) | None => {}
        }

        if let Some(kind) = FindKind::from_key(ch) {
            self.pending = Some(VisualPending::Find(kind));
            return vec![];
        }

        if let Some(motion) = motion_for_key(ch) {
            return move_to(motion);
        }

        match ch {
            'g' => {
                self.pending = Some(VisualPending::G);
                vec![]
            }
            'd' | 'x' => self.operate(Operator::Delete, cursor),
            'c' | 's' => self.operate(Operator::Change, cursor),
            'y' => self.operate(Operator::Yank, cursor),
            'o' => {
                // Jump to the other end of the selection.
                let other = std::mem::replace(&mut self.anchor, cursor);
                vec![AppEvent::Cursor(CursorEvent::SetPosition {
                    line: other.line(),
                    col: other.col(),
                })]
            }
            'v' => self.toggle(RangeKind::Charwise),
            'V' => self.toggle(RangeKind::Linewise),
            _ => vec![],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(ch: char) -> KeyEvent {
        KeyEvent::new(KeyCode::Char(ch), KeyModifiers::NONE)
    }

    #[test]
    fn should_select_both_ends_inclusively_in_charwise_mode() {
        let mode = VisualMode::new(Position::new(0, 4), RangeKind::Charwise);

        let selection = mode.selection(Position::new(0, 1)).expect("selection");

        assert_eq!(selection.start(), Position::new(0, 1));
        assert_eq!(selection.end(), Position::new(0, 5));
    }

    #[test]
    fn should_select_whole_lines_in_line_mode() {
        let mode = VisualMode::new(Position::new(3, 2), RangeKind::Linewise);

        let selection = mode.selection(Position::new(1, 0)).expect("selection");

        assert_eq!(selection.kind(), RangeKind::Linewise);
        assert_eq!(selection.start().line(), 1);
        assert_eq!(selection.end().line(), 3);
    }

    #[test]
    fn should_move_cursor_on_motion_keys() {
        let mut mode = VisualMode::new(Position::new(0, 0), RangeKind::Charwise);

        assert_eq!(
            mode.handle_key(key('w'), Position::new(0, 0)),
            vec![AppEvent::Cursor(CursorEvent::Move(Motion::WordForward))]
        );
    }

    #[test]
    fn should_wait_for_char_after_find_key() {
        let mut mode = VisualMode::new(Position::new(0, 0), RangeKind::Charwise);

        assert!(mode.handle_key(key('t'), Position::new(0, 0)).is_empty());
        assert_eq!(
            mode.handle_key(key('x'), Position::new(0, 0)),
            vec![AppEvent::Cursor(CursorEvent::Move(Motion::TillForward(
                'x'
            )))]
        );
    }

    #[test]
    fn should_operate_on_selection_and_leave_visual_mode() {
        let mut mode = VisualMode::new(Position::new(0, 0), RangeKind::Charwise);
        let cursor = Position::new(0, 2);
        let selection = mode.selection(cursor).expect("selection");

        assert_eq!(
            mode.handle_key(key('d'), cursor),
            vec![
                AppEvent::Operate(Operator::Delete, OperatorTarget::Selection(selection)),
                AppEvent::ChangeToMode(EditorMode::Normal),
            ]
        );
    }

    #[test]
    fn should_swap_anchor_and_cursor_on_o() {
        let mut mode = VisualMode::new(Position::new(0, 0), RangeKind::Charwise);

        let events = mode.handle_key(key('o'), Position::new(2, 3));

        assert_eq!(
            events,
            vec![AppEvent::Cursor(CursorEvent::SetPosition {
                line: 0,
                col: 0
            })]
        );
        assert_eq!(mode.anchor, Position::new(2, 3));
    }

    #[test]
    fn should_switch_kind_or_exit_on_v_keys() {
        let mut mode = VisualMode::new(Position::new(0, 0), RangeKind::Charwise);

        assert!(mode.handle_key(key('V'), Position::new(0, 0)).is_empty());
        assert_eq!(mode.get_current_mode(), EditorMode::VisualLine);
        assert_eq!(
            mode.handle_key(key('V'), Position::new(0, 0)),
            vec![AppEvent::ChangeToMode(EditorMode::Normal)]
        );
    }

    #[test]
    fn should_exit_on_esc() {
        let mut mode = VisualMode::new(Position::new(0, 0), RangeKind::Linewise);

        assert_eq!(
            mode.handle_key(KeyEvent::from(KeyCode::Esc), Position::new(0, 0)),
            vec![AppEvent::ChangeToMode(EditorMode::Normal)]
        );
    }
}
