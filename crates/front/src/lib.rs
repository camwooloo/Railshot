//! Everything of Railshot that is not the engine itself: how its windows look, the home page of the program,
//! setup and updates, connecting Claude, and watching what AI tools do.
//!
//! The engine shows the home page and its editors in one window. The small program `railshot-start` opens it, and
//! is the window of the installer and of updates.

pub mod claude;
pub mod clips;
pub mod home;
pub mod look;
pub mod notes;
pub mod pc;
pub mod project;
pub mod setup;
pub mod themes;
pub mod tray;
pub mod update;
pub mod watch;
pub mod window;
