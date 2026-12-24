//! Rules for when the recording controls may act. The C++ side of this
//! interface is `src/GUI/RecordRules.hpp`; the two must be kept in step.

const IGNORE: i32 = 0;
const ASK_USER: i32 = 1;
const PROCEED: i32 = 2;

fn can_control_page(busy: bool, page_started: bool, wait_saving: bool) -> bool {
    !busy && page_started && !wait_saving
}

fn request(allowed: bool, ask_user: bool) -> i32 {
    if !allowed {
        IGNORE
    } else if ask_user {
        ASK_USER
    } else {
        PROCEED
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn ssr_record_can_pause(
    busy: bool,
    page_started: bool,
    output_started: bool,
    wait_saving: bool,
) -> bool {
    can_control_page(busy, page_started, wait_saving) && output_started
}

#[unsafe(no_mangle)]
pub extern "C" fn ssr_record_start_pause_means_pause(
    page_started: bool,
    output_started: bool,
) -> bool {
    page_started && output_started
}

/// Used by both cancel and save. For save, `ask_user` means that there is
/// nothing to save and the user must be told so.
#[unsafe(no_mangle)]
pub extern "C" fn ssr_record_request(
    busy: bool,
    page_started: bool,
    wait_saving: bool,
    ask_user: bool,
) -> i32 {
    request(can_control_page(busy, page_started, wait_saving), ask_user)
}
