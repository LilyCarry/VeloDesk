pub mod capture;
pub mod config;
pub mod encoder;
pub mod input;
pub mod platform;
pub mod privacy;
pub mod terminal;
pub mod window_mgr;

pub use capture::{RawFrame, ScreenCapturer};
pub use config::{
    app_config_dir, clear_unlock_credential, load_devices, load_host_config, load_shortcuts,
    save_devices, save_host_config, save_shortcuts, set_config_dir_override,
    store_unlock_credential, unlock_capability_status, HostPersistentConfig, SavedDevice,
    ShortcutItem,
};
pub use encoder::{
    probe_available_encoders, AnnexBParser, EncodedFrame, MjpegRustEncoder, UnifiedEncoder,
};
pub use input::{InputInjector, VELODESK_INPUT_MAGIC};
pub use platform::{
    create_capturer, create_input_injector, create_privacy_controller, execute_system_action,
    get_clipboard_text, set_clipboard_text,
};
pub use privacy::{PrivacyController, PrivacyManager};
pub use terminal::PtySession;
pub use window_mgr::{create_window_manager, WindowManager};
