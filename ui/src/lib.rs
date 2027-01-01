//! The GPUI interface.

mod about;
mod common;
mod done;
mod input;
mod opengl;
mod output;
mod record;
mod recorder;
mod schedule;
mod system;
mod welcome;
mod wizard;
mod x11;

pub use about::run_about;
pub use wizard::run_welcome;
