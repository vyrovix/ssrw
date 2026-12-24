#pragma once

// Rules for when the recording controls may act. The logic is in Rust
// (rust-src/record_rules.rs); the declarations here must match it.
// Names here must avoid X11 macros such as None, Status and Success.

extern "C" {
bool ssr_record_can_pause(bool busy, bool page_started, bool output_started, bool wait_saving);
bool ssr_record_start_pause_means_pause(bool page_started, bool output_started);
int ssr_record_request(bool busy, bool page_started, bool wait_saving, bool ask_user);
}

namespace RecordRules {

struct State {
	bool busy, page_started, output_started, wait_saving;
};

enum class Request { Ignore = 0, AskUser = 1, Proceed = 2 };

inline bool CanPause(const State& s) {
	return ssr_record_can_pause(s.busy, s.page_started, s.output_started, s.wait_saving);
}
inline bool StartPauseMeansPause(const State& s) {
	return ssr_record_start_pause_means_pause(s.page_started, s.output_started);
}
inline Request Cancel(const State& s, bool needs_confirmation) {
	return static_cast<Request>(ssr_record_request(s.busy, s.page_started, s.wait_saving, needs_confirmation));
}
// AskUser here means: tell the user that there is nothing to save, and stop.
inline Request Save(const State& s, bool nothing_to_save) {
	return static_cast<Request>(ssr_record_request(s.busy, s.page_started, s.wait_saving, nothing_to_save));
}

}
