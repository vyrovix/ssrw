#pragma once

// Qt-free rules for when the recording controls may act.
// Names here must avoid X11 macros such as None, Status and Success.
namespace RecordRules {

struct State {
	bool busy, page_started, output_started, wait_saving;
};

enum class Request { Ignore, AskUser, Proceed };

inline bool CanControlPage(const State& s) { return !s.busy && s.page_started && !s.wait_saving; }
inline bool CanPause(const State& s) { return CanControlPage(s) && s.output_started; }
inline bool StartPauseMeansPause(const State& s) { return s.page_started && s.output_started; }

inline Request Cancel(const State& s, bool needs_confirmation) {
	if(!CanControlPage(s))
		return Request::Ignore;
	return needs_confirmation? Request::AskUser : Request::Proceed;
}

// AskUser here means: tell the user that there is nothing to save, and stop.
inline Request Save(const State& s, bool nothing_to_save) {
	if(!CanControlPage(s))
		return Request::Ignore;
	return nothing_to_save? Request::AskUser : Request::Proceed;
}

}
