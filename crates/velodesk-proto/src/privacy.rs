use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct PrivacyConfig {
    pub black_screen_block_input: bool,
    pub auto_lock_on_disconnect: bool,
    pub auto_unlock_on_connect: bool,
}
