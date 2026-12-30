/*
Copyright (c) 2012-2020 Maarten Baert <maarten-baert@hotmail.com>

This file is part of SimpleScreenRecorder.

SimpleScreenRecorder is free software: you can redistribute it and/or modify
it under the terms of the GNU General Public License as published by
the Free Software Foundation, either version 3 of the License, or
(at your option) any later version.

SimpleScreenRecorder is distributed in the hope that it will be useful,
but WITHOUT ANY WARRANTY; without even the implied warranty of
MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
GNU General Public License for more details.

You should have received a copy of the GNU General Public License
along with SimpleScreenRecorder.  If not, see <http://www.gnu.org/licenses/>.
*/

#pragma once
#include "Libav.hpp"

#include "SourceSink.hpp"
#include "MutexDataPair.hpp"

#if SSR_USE_PIPEWIRE

#include <pipewire/pipewire.h>
#include <spa/param/video/format-utils.h>
#include <spa/param/props.h>
#include <spa/debug/types.h>

#include <condition_variable>

class PipeWireInput : public VideoSource {

private:
	struct PipeWireBuffer {
		void *m_data;
		size_t m_size;
	};

private:
	std::string m_node_id;
	unsigned int m_width, m_height, m_frame_rate; // size of the PipeWire buffers
	unsigned int m_frame_width, m_frame_height; // size of the captured region, zero until the first frame
	AVPixelFormat m_pixel_format;
	int m_colorspace;
	unsigned int m_buffers;

	std::atomic<uint32_t> m_frame_counter;
	int64_t m_fps_last_timestamp;
	uint32_t m_fps_last_counter;
	double m_fps_current;

	pw_main_loop *m_loop;
	pw_stream_events m_stream_events;
	pw_stream *m_stream;
	spa_hook m_stream_listener;
	std::vector<PipeWireBuffer> m_pw_buffers;

	// The XDG portal supplies a restricted PipeWire socket. In that mode we
	// create the context/core explicitly instead of using pw_stream_new_simple.
	bool m_use_remote;
	int m_remote_fd;
	uint32_t m_target_node_id;
	uint64_t m_target_serial;
	pw_context *m_context;
	pw_core *m_core;

	std::mutex m_format_mutex;
	std::condition_variable m_format_condition;

	std::thread m_thread;
	std::atomic<bool> m_should_stop, m_error_occurred;

public:
	PipeWireInput(const std::string& node_id, unsigned int width, unsigned int height, unsigned int frame_rate);
	PipeWireInput(int remote_fd, uint32_t target_node_id, uint64_t target_serial,
				  unsigned int width, unsigned int height, unsigned int frame_rate);
	~PipeWireInput();

	// Reads the current size of the captured region (the stream size until the first frame arrives).
	// This function is thread-safe.
	void GetCurrentSize(unsigned int* width, unsigned int* height);

	// Waits until PipeWire has selected a concrete video format, then briefly for
	// the first frame, which carries the crop region. This is used by the portal
	// backend so recording never starts with placeholder or uncropped dimensions.
	bool WaitForFormat(unsigned int timeout_ms);

	// Stops the stream and releases PipeWire resources. Safe to call more than once.
	void StopCapture();

	// Returns the total number of captured frames.
	// This function is thread-safe.
	double GetFPS();

	// Returns whether an error has occurred in the input thread.
	// This function is thread-safe.
	inline bool HasErrorOccurred() { return m_error_occurred; }

private:
	void Init();
	void Free();

private:
	void AllocateBuffers(unsigned int width, unsigned int height);
	void FreeBuffers();

private:
	void InputThread();
	static void OnProcess(void *userdata);
	static void OnParamChange(void *userdata, uint32_t id, const struct spa_pod *param);

};

#endif
