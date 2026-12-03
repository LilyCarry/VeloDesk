use anyhow::Result;
use std::time::Duration;
use velodesk_proto::messages::{MacroStep, MouseButtonKind};

/// Tag placed on dwExtraInfo (Windows) so low-level privacy input hooks distinguish
/// remote-injected events from local physical keyboard/mouse events.
pub const VELODESK_INPUT_MAGIC: usize = 0x5645_4C4F;

pub trait InputInjector: Send + Sync {
    fn mouse_move_abs(&self, monitor_id: u16, norm_x: f64, norm_y: f64) -> Result<()>;
    fn mouse_move_px(&self, px: i32, py: i32) -> Result<()>;
    fn mouse_move_rel(&self, dx: i32, dy: i32) -> Result<()>;
    fn mouse_button(
        &self,
        monitor_id: u16,
        button: MouseButtonKind,
        down: bool,
        norm_x: f64,
        norm_y: f64,
    ) -> Result<()>;
    fn mouse_button_px(
        &self,
        button: MouseButtonKind,
        down: bool,
        px: i32,
        py: i32,
    ) -> Result<()>;
    fn mouse_wheel(&self, delta_x: f64, delta_y: f64) -> Result<()>;
    fn key_event(&self, code: &str, down: bool) -> Result<()>;
    fn type_text(&self, text: &str) -> Result<()>;

    fn execute_combo(&self, keys: &[String], hold_ms: u32) -> Result<()> {
        for key in keys {
            self.key_event(key, true)?;
        }
        std::thread::sleep(Duration::from_millis(hold_ms.clamp(15, 2000) as u64));
        for key in keys.iter().rev() {
            let _ = self.key_event(key, false);
        }
        Ok(())
    }

    fn execute_macro(&self, steps: &[MacroStep]) -> Result<()> {
        for step in steps {
            self.execute_combo(&step.keys, step.hold_ms)?;
            if step.delay_after_ms > 0 {
                std::thread::sleep(Duration::from_millis(step.delay_after_ms.min(5000) as u64));
            }
        }
        Ok(())
    }
}
