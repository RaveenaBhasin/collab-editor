mod service_trait;
mod websocket;
mod autosave;
mod presence;

pub use service_trait::Service;
pub use websocket::WebSocketService;
pub use autosave::AutoSaveService;
pub use presence::PresenceService;
