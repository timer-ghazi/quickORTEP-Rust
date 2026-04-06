use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use crate::command::Command;

/// Messages that flow through the application's main event channel.
pub enum AppMessage {
    /// A user-initiated command (keyboard, mouse, etc.)
    UserCommand(Command),
    /// A periodic tick from the animation timer thread.
    AnimationTick,
}

/// Controls whether the animation timer thread sends ticks.
pub struct AnimationControl {
    running: Arc<AtomicBool>,
}

impl AnimationControl {
    /// Enable tick delivery.
    pub fn start(&self) {
        self.running.store(true, Ordering::SeqCst);
    }

    /// Disable tick delivery.
    pub fn stop(&self) {
        self.running.store(false, Ordering::SeqCst);
    }

    /// Returns `true` if ticks are currently being sent.
    pub fn is_running(&self) -> bool {
        self.running.load(Ordering::SeqCst)
    }
}

/// Spawn a background thread that sends [`AppMessage::AnimationTick`] at the
/// requested rate.  Ticks are only sent while [`AnimationControl::is_running`]
/// returns `true`.  The thread exits cleanly when the receiving end of the
/// channel is dropped.
pub fn spawn_animation_timer(
    sender: mpsc::Sender<AppMessage>,
    tick_rate_hz: u32,
) -> AnimationControl {
    let running = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&running);

    let tick_interval = Duration::from_micros(1_000_000 / tick_rate_hz as u64);

    thread::spawn(move || loop {
        thread::sleep(tick_interval);
        if flag.load(Ordering::SeqCst) {
            if sender.send(AppMessage::AnimationTick).is_err() {
                // Receiver dropped — exit cleanly.
                break;
            }
        }
    });

    AnimationControl { running }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_animation_control_default_stopped() {
        let (_tx, _rx) = mpsc::channel::<AppMessage>();
        let control = spawn_animation_timer(_tx, 60);
        assert!(!control.is_running(), "control should start stopped");
    }

    #[test]
    fn test_animation_control_start_stop() {
        let (tx, _rx) = mpsc::channel::<AppMessage>();
        let control = spawn_animation_timer(tx, 60);

        assert!(!control.is_running());
        control.start();
        assert!(control.is_running());
        control.stop();
        assert!(!control.is_running());
    }

    #[test]
    fn test_timer_sends_ticks_when_running() {
        let (tx, rx) = mpsc::channel::<AppMessage>();
        let control = spawn_animation_timer(tx, 100);

        // Drain any spurious messages first.
        while rx.try_recv().is_ok() {}

        // Start and wait long enough for several ticks.
        control.start();
        thread::sleep(Duration::from_millis(80));

        let mut count = 0;
        while rx.try_recv().is_ok() {
            count += 1;
        }
        assert!(count > 0, "expected ticks while running, got {count}");

        // Stop and verify no more ticks arrive.
        control.stop();
        // Give the timer thread time to observe the flag.
        thread::sleep(Duration::from_millis(30));
        // Drain anything in-flight from the stop transition.
        while rx.try_recv().is_ok() {}

        // Now nothing new should appear.
        thread::sleep(Duration::from_millis(50));
        let stale = rx.try_recv();
        assert!(
            stale.is_err(),
            "expected no ticks after stop, but got one"
        );
    }

    #[test]
    fn test_timer_stops_when_receiver_dropped() {
        let (tx, rx) = mpsc::channel::<AppMessage>();
        let control = spawn_animation_timer(tx, 100);
        control.start();
        // Drop the receiver — the timer thread should exit without panicking.
        drop(rx);
        // Give the thread time to notice.
        thread::sleep(Duration::from_millis(50));
        // If we get here without a panic, the test passes.
    }
}
