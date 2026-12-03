use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub struct TerminalSize {
    pub cols: u16,
    pub rows: u16,
}

impl TerminalSize {
    pub fn sanitized(cols: u16, rows: u16) -> Self {
        Self {
            cols: cols.clamp(10, 500),
            rows: rows.clamp(4, 200),
        }
    }
}
