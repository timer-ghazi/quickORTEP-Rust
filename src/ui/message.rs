use std::time::{Duration, Instant, SystemTime};
use crate::render::canvas::Canvas;
use crate::render::color::Color;
use crate::render::config::RenderConfig;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MessageLevel {
    Info,
    Warning,
    Error,
}

#[derive(Debug, Clone)]
pub struct Message {
    pub text: String,
    pub level: MessageLevel,
    pub created: Instant,
    pub timestamp: String,
}

pub struct MessagePanel {
    messages: Vec<Message>,
    max_messages: usize,
    expiry: Duration,
}

impl Default for MessagePanel {
    fn default() -> Self {
        Self::new()
    }
}

impl MessagePanel {
    pub fn new() -> Self {
        Self::new_with_max(3)
    }

    pub fn new_with_max(max_messages: usize) -> Self {
        Self { messages: Vec::new(), max_messages, expiry: Duration::from_secs(600) }
    }

    pub fn push(&mut self, text: &str, level: MessageLevel) {
        let now = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap_or_default();
        let total_secs = now.as_secs();
        let hours = (total_secs / 3600) % 24;
        let mins = (total_secs / 60) % 60;
        let timestamp = format!("{:02}:{:02}", hours, mins);

        self.messages.push(Message {
            text: text.to_string(),
            level,
            created: Instant::now(),
            timestamp,
        });
        if self.messages.len() > self.max_messages {
            self.messages.remove(0);
        }
    }

    pub fn info(&mut self, text: &str) { self.push(text, MessageLevel::Info); }
    pub fn warning(&mut self, text: &str) { self.push(text, MessageLevel::Warning); }
    pub fn error(&mut self, text: &str) { self.push(text, MessageLevel::Error); }

    pub fn prune(&mut self) {
        let now = Instant::now();
        self.messages.retain(|m| now.duration_since(m.created) < self.expiry);
    }

    pub fn draw(&self, canvas: &mut dyn Canvas, config: &RenderConfig) {
        let (_w, h) = canvas.size();
        let x = config.hud_x;
        let mut y = h as f64 - config.messages_y_offset;
        let line_height = config.messages_line_spacing;

        for msg in self.messages.iter().rev() {
            let color = match msg.level {
                MessageLevel::Info => config.message_color,
                MessageLevel::Warning => Color::new(255, 200, 0),
                MessageLevel::Error => Color::new(255, 50, 50),
            };
            let display_text = format!("[{}] : {}", msg.timestamp, msg.text);
            canvas.draw_text(x, y, &display_text, color, config.messages_font_size);
            y -= line_height;
        }
    }

    pub fn len(&self) -> usize { self.messages.len() }
    pub fn is_empty(&self) -> bool { self.messages.is_empty() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_push_and_len() {
        let mut panel = MessagePanel::new();
        assert!(panel.is_empty());
        panel.info("Hello");
        assert_eq!(panel.len(), 1);
        panel.warning("Warning!");
        assert_eq!(panel.len(), 2);
    }

    #[test]
    fn test_max_messages() {
        let mut panel = MessagePanel::new();
        panel.info("1");
        panel.info("2");
        panel.info("3");
        panel.info("4");
        assert_eq!(panel.len(), 3);
    }

    #[test]
    fn test_message_levels() {
        let mut panel = MessagePanel::new();
        panel.push("test", MessageLevel::Info);
        panel.push("warn", MessageLevel::Warning);
        panel.push("err", MessageLevel::Error);
        assert_eq!(panel.messages[0].level, MessageLevel::Info);
        assert_eq!(panel.messages[1].level, MessageLevel::Warning);
        assert_eq!(panel.messages[2].level, MessageLevel::Error);
    }
}
