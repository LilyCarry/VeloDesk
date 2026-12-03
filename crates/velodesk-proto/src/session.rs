use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct ClientCapabilities {
    pub webcodecs_h264: bool,
    pub webcodecs_hevc: bool,
    pub hdr_display: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct UnlockCapabilityStatus {
    pub configured: bool,
    pub supported: bool,
    pub detail: String,
}
