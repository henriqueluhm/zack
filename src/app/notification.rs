//! Notification state and events for user-facing messages.
//!
//! Provides a session log of notifications plus a visible toast stack (max 5).
//! Callers emit [`NotificationEvent`] via helper functions like [`notify_error`].

use crate::event::AppEvent;
use std::collections::HashMap;

pub const MAX_VISIBLE: usize = 5;
pub const MAX_HISTORY: usize = 50;

/// Severity / style of a notification.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotificationLevel {
    Error,
    Warn,
    Info,
    Success,
}

impl NotificationLevel {
    /// Auto-dismiss duration in ticks at 30 FPS.
    pub fn dismiss_ticks(self) -> u32 {
        match self {
            Self::Error => 150,
            Self::Warn | Self::Info => 120,
            Self::Success => 90,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Error => "ERR",
            Self::Warn => "WRN",
            Self::Info => "INF",
            Self::Success => "OK",
        }
    }
}

/// A single stored notification in the session log.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Notification {
    pub id: u64,
    pub message: String,
    pub level: NotificationLevel,
}

/// Events that mutate notification state.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NotificationEvent {
    Show {
        message: String,
        level: NotificationLevel,
    },
    DismissVisible,
    OpenHistory,
    CloseHistory,
    ClearHistory,
}

/// Manages visible toasts and the full session history.
#[derive(Debug, Default)]
pub struct NotificationState {
    history: Vec<Notification>,
    visible: Vec<u64>,
    next_id: u64,
    dismiss_after: HashMap<u64, u32>,
}

impl NotificationState {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn history(&self) -> &[Notification] {
        &self.history
    }

    pub fn visible_notifications(&self) -> Vec<&Notification> {
        let by_id: HashMap<u64, &Notification> = self.history.iter().map(|n| (n.id, n)).collect();

        self.visible
            .iter()
            .filter_map(|id| by_id.get(id).copied())
            .collect()
    }

    pub fn handle_event(&mut self, event: NotificationEvent) {
        match event {
            NotificationEvent::Show { message, level } => self.show(message, level),
            NotificationEvent::DismissVisible => self.dismiss_visible(),
            NotificationEvent::ClearHistory => self.clear_all(),
            NotificationEvent::OpenHistory | NotificationEvent::CloseHistory => {}
        }
    }

    pub fn show(&mut self, message: String, level: NotificationLevel) {
        let id = self.next_id;
        self.next_id += 1;

        self.history.push(Notification { id, message, level });

        if self.history.len() > MAX_HISTORY {
            let overflow = self.history.len() - MAX_HISTORY;
            let removed_ids: Vec<u64> = self.history.drain(..overflow).map(|n| n.id).collect();
            self.visible.retain(|id| !removed_ids.contains(id));
            for removed_id in removed_ids {
                self.dismiss_after.remove(&removed_id);
            }
        }

        self.visible.push(id);
        if self.visible.len() > MAX_VISIBLE {
            let dropped = self.visible.remove(0);
            self.dismiss_after.remove(&dropped);
        }

        self.dismiss_after.insert(id, level.dismiss_ticks());
    }

    pub fn dismiss_visible(&mut self) {
        self.visible.clear();
        self.dismiss_after.clear();
    }

    pub fn clear_all(&mut self) {
        self.history.clear();
        self.visible.clear();
        self.dismiss_after.clear();
    }

    /// Decrement dismiss timers; remove expired notifications from the visible stack.
    pub fn tick(&mut self) {
        let mut expired = vec![];
        for id in &self.visible {
            if let Some(remaining) = self.dismiss_after.get_mut(id) {
                if *remaining > 0 {
                    *remaining -= 1;
                }
                if *remaining == 0 {
                    expired.push(*id);
                }
            }
        }
        for id in expired {
            self.visible.retain(|visible_id| *visible_id != id);
            self.dismiss_after.remove(&id);
        }
    }
}

pub fn show_notification(level: NotificationLevel, message: impl Into<String>) -> AppEvent {
    AppEvent::Notification(NotificationEvent::Show {
        message: message.into(),
        level,
    })
}

pub fn notify_error(message: impl Into<String>) -> AppEvent {
    show_notification(NotificationLevel::Error, message)
}

#[allow(dead_code)]
pub fn notify_warn(message: impl Into<String>) -> AppEvent {
    show_notification(NotificationLevel::Warn, message)
}

#[allow(dead_code)]
pub fn notify_info(message: impl Into<String>) -> AppEvent {
    show_notification(NotificationLevel::Info, message)
}

pub fn notify_success(message: impl Into<String>) -> AppEvent {
    show_notification(NotificationLevel::Success, message)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_add_to_history_and_visible_when_show() {
        let mut state = NotificationState::new();

        state.show(String::from("hello"), NotificationLevel::Info);

        assert_eq!(state.history().len(), 1);
        assert_eq!(state.visible.len(), 1);
        assert_eq!(state.history()[0].message, "hello");
    }

    #[test]
    fn should_cap_visible_at_five_when_many_shown() {
        let mut state = NotificationState::new();

        for i in 0..7 {
            state.show(format!("msg {i}"), NotificationLevel::Info);
        }

        assert_eq!(state.visible.len(), MAX_VISIBLE);
        assert_eq!(state.history().len(), 7);
        assert_eq!(
            state.visible_notifications().last().unwrap().message,
            "msg 6"
        );
    }

    #[test]
    fn should_remove_from_visible_but_keep_history_when_dismissed() {
        let mut state = NotificationState::new();

        state.show(String::from("a"), NotificationLevel::Error);
        state.show(String::from("b"), NotificationLevel::Error);
        state.dismiss_visible();

        assert!(state.visible.is_empty());
        assert_eq!(state.history().len(), 2);
    }

    #[test]
    fn should_expire_visible_after_ticks() {
        let mut state = NotificationState::new();

        state.show(String::from("bye"), NotificationLevel::Success);

        let ticks = NotificationLevel::Success.dismiss_ticks();
        for _ in 0..ticks {
            state.tick();
        }

        assert!(state.visible.is_empty());
        assert_eq!(state.history().len(), 1);
    }

    #[test]
    fn should_trim_history_when_exceeding_max() {
        let mut state = NotificationState::new();

        for i in 0..(MAX_HISTORY + 5) {
            state.show(format!("msg {i}"), NotificationLevel::Info);
        }

        assert_eq!(state.history().len(), MAX_HISTORY);
        assert_eq!(state.history().first().unwrap().message, "msg 5");
    }

    #[test]
    fn should_clear_all_history_when_clear_history_event() {
        let mut state = NotificationState::new();

        state.show(String::from("a"), NotificationLevel::Info);
        state.show(String::from("b"), NotificationLevel::Error);
        state.handle_event(NotificationEvent::ClearHistory);

        assert!(state.history().is_empty());
        assert!(state.visible.is_empty());
    }
}
