//! Interactive components adapted from fursonek/smooth, GPL-3.0-only.
//! The application owns the message pump, deadlines and Windows session.
mod acts;
mod app;
mod clips;
mod drop;
mod icons;
mod input;
pub mod install;
mod jobs;
mod layout;
mod overlay;
mod pick;
pub mod render;
mod search;
mod state;
mod surface;
mod take;
mod ui;
mod uia;
mod views;
mod win;
pub use app::{App as Desktop, Run};
pub use win::{call, Call};
mod request;
mod vault;
