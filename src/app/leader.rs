//! Leader key chord state machine (Space-prefixed shortcuts in normal mode).
//!
//! Supported chords:
//! - `Space` `u` `n` → dismiss visible notifications
//! - `Space` `u` `h` → open notification history

use crate::app::notification::NotificationEvent;
use crate::event::AppEvent;
use crossterm::event::{KeyCode, KeyEvent};
use std::time::{Duration, Instant};

pub const LEADER_TIMEOUT: Duration = Duration::from_millis(500);

/// Leader chord progression state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LeaderState {
    Idle,
    AfterLeader,
    AfterLeaderU,
}

#[derive(Debug)]
pub struct Leader {
    pub state: LeaderState,
    last_key_at: Option<Instant>,
}

impl Default for Leader {
    fn default() -> Self {
        Self::new()
    }
}

impl Leader {
    pub fn new() -> Self {
        Self {
            state: LeaderState::Idle,
            last_key_at: None,
        }
    }

    /// Handle a key while in normal mode with editor focus.
    ///
    /// Returns `(consumed, events)`. When `consumed` is true the key should not
    /// be passed to the current editing mode.
    pub fn handle_key(&mut self, key: KeyEvent) -> (bool, Vec<AppEvent>) {
        match self.state {
            LeaderState::Idle => {
                if key.code == KeyCode::Char(' ') {
                    self.state = LeaderState::AfterLeader;
                    self.last_key_at = Some(Instant::now());
                    (true, vec![])
                } else {
                    (false, vec![])
                }
            }
            LeaderState::AfterLeader => {
                self.last_key_at = Some(Instant::now());
                match key.code {
                    KeyCode::Esc => {
                        self.reset();
                        (true, vec![])
                    }
                    KeyCode::Char('u') => {
                        self.state = LeaderState::AfterLeaderU;
                        (true, vec![])
                    }
                    _ => {
                        self.reset();
                        (false, vec![])
                    }
                }
            }
            LeaderState::AfterLeaderU => {
                self.last_key_at = Some(Instant::now());
                let events = match key.code {
                    KeyCode::Esc => {
                        self.reset();
                        return (true, vec![]);
                    }
                    KeyCode::Char('n') => vec![AppEvent::Notification(
                        NotificationEvent::DismissVisible,
                    )],
                    KeyCode::Char('h') => {
                        vec![AppEvent::Notification(NotificationEvent::OpenHistory)]
                    }
                    _ => vec![],
                };
                self.reset();
                (true, events)
            }
        }
    }

    pub fn tick(&mut self) {
        if self.state == LeaderState::Idle {
            return;
        }
        if let Some(last) = self.last_key_at {
            if last.elapsed() > LEADER_TIMEOUT {
                self.reset();
            }
        }
    }

    pub fn reset(&mut self) {
        self.state = LeaderState::Idle;
        self.last_key_at = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

    fn key(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::NONE)
    }

    #[test]
    fn should_complete_un_chord_when_space_u_n() {
        let mut leader = Leader::new();

        let (consumed, events) = leader.handle_key(key(KeyCode::Char(' ')));
        assert!(consumed);
        assert!(events.is_empty());

        let (consumed, events) = leader.handle_key(key(KeyCode::Char('u')));
        assert!(consumed);
        assert!(events.is_empty());

        let (consumed, events) = leader.handle_key(key(KeyCode::Char('n')));
        assert!(consumed);
        assert!(matches!(
            events.first(),
            Some(AppEvent::Notification(NotificationEvent::DismissVisible))
        ));
        assert_eq!(leader.state, LeaderState::Idle);
    }

    #[test]
    fn should_open_history_on_space_u_h() {
        let mut leader = Leader::new();

        leader.handle_key(key(KeyCode::Char(' ')));
        leader.handle_key(key(KeyCode::Char('u')));
        let (_, events) = leader.handle_key(key(KeyCode::Char('h')));

        assert!(matches!(
            events.first(),
            Some(AppEvent::Notification(NotificationEvent::OpenHistory))
        ));
    }

    #[test]
    fn should_reset_on_timeout() {
        let mut leader = Leader::new();

        leader.handle_key(key(KeyCode::Char(' ')));
        leader.last_key_at = Some(Instant::now() - LEADER_TIMEOUT - Duration::from_millis(1));
        leader.tick();

        assert_eq!(leader.state, LeaderState::Idle);
    }
}
