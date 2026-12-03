use anyhow::Result;
use velodesk_proto::MonitorInfo;

#[derive(Debug, Clone, Default)]
pub struct RawFrame {
    pub monitor_id: u16,
    pub width: u32,
    pub height: u32,
    pub bgra: Vec<u8>,
    pub timestamp_us: u64,
}

pub trait ScreenCapturer: Send + Sync {
    fn enumerate_monitors(&self) -> Result<Vec<MonitorInfo>>;
    fn capture_monitor_into(&self, monitor_id: u16, out: &mut RawFrame) -> Result<()>;

    fn capture_monitor(&self, monitor_id: u16) -> Result<RawFrame> {
        let mut frame = RawFrame::default();
        self.capture_monitor_into(monitor_id, &mut frame)?;
        Ok(frame)
    }
}
