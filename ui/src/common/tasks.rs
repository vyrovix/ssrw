//! Work that goes on beside a window.

use std::process::Command;
use std::thread;
use std::time::Duration;

use gpui::{Context, Task};

/// Calls `tick` once every `period`, for as long as the view lives and the
/// returned task is kept or detached.
pub(crate) fn every<V: 'static>(
    period: Duration,
    cx: &mut Context<V>,
    tick: impl FnMut(&mut V, &mut Context<V>) + 'static,
) -> Task<()> {
    cx.spawn(async move |this, cx| {
        let mut tick = tick;
        loop {
            cx.background_executor().timer(period).await;
            if this.update(cx, |this, cx| tick(this, cx)).is_err() {
                break;
            }
        }
    })
}

/// Starts another program and leaves it running.
pub(crate) fn launch(command: &mut Command) -> std::io::Result<()> {
    let mut child = command.spawn()?;
    // Waited for, so that it does not linger once it exits.
    thread::spawn(move || child.wait());
    Ok(())
}
