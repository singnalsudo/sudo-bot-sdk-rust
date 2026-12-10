//! Official Rust SDK for the Sudo Messenger Bot API.

mod bot;
mod error;
mod webapp;

pub use bot::{Bot, BotCommand, Message, Update};
pub use error::{Result, SudoBotError};
pub use webapp::verify_webapp_init_data;
