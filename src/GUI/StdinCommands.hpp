#pragma once
#include <cstddef>

// Standard input is read by Rust (rust-src/stdin_commands.rs).
// The declarations and event numbers here must match it.

enum { SSR_STDIN_LINE = 0, SSR_STDIN_CLOSED = 1, SSR_STDIN_FAILED = 2 };

extern "C" {
typedef void (*SSRStdinCallback)(void* context, int kind, const char* data, size_t size);
void ssr_stdin_start(SSRStdinCallback callback, void* context);
void ssr_stdin_stop();
}
