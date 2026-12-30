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

#include "PipeWireInput.hpp"

#if SSR_USE_PIPEWIRE

#include "Log.hpp"
#include "AVWrapper.hpp"
#include "Synchronizer.hpp"
#include "VideoEncoder.hpp"

#include <spa/buffer/meta.h>
#include <spa/param/buffers.h>
#include <spa/pod/builder.h>
#include <spa/utils/result.h>

#include <algorithm>
#include <chrono>

extern "C" {
#include <libavutil/imgutils.h>
#include <libavutil/pixdesc.h>
}

PipeWireInput::PipeWireInput(const std::string& node_id, unsigned int width, unsigned int height, unsigned int frame_rate) {

	m_node_id = node_id;
	m_width = width;
	m_height = height;
	m_frame_width = 0;
	m_frame_height = 0;
	m_frame_rate = frame_rate;
	m_pixel_format = AV_PIX_FMT_NONE;
	m_colorspace = SWS_CS_DEFAULT;
	m_buffers = 4;
	m_use_remote = false;
	m_remote_fd = -1;
	m_target_node_id = PW_ID_ANY;
	m_target_serial = 0;
	m_context = nullptr;
	m_core = nullptr;

	m_loop = nullptr;
	m_stream = nullptr;

	if(m_width == 0 || m_height == 0) {
		Log::Error("[PipeWireInput::Init] " + Log::Translate("Logger", QT_TRANSLATE_NOOP("Logger", "Error: Width or height is zero!")));
		throw PipeWireException();
	}
	if(m_width > SSR_MAX_IMAGE_SIZE || m_height > SSR_MAX_IMAGE_SIZE) {
		Log::Error("[PipeWireInput::Init] " + Log::Format(Log::Translate("Logger", QT_TRANSLATE_NOOP("Logger", "Error: Width or height is too large, the maximum width and height is %1!")), {Log::Str(SSR_MAX_IMAGE_SIZE)}));
		throw PipeWireException();
	}
	if(m_width % 2 != 0 || m_height % 2 != 0) {
		Log::Error("[PipeWireInput::Init] " + Log::Translate("Logger", QT_TRANSLATE_NOOP("Logger", "Error: Width or height is not an even number!")));
		throw PipeWireException();
	}

	try {
		Init();
	} catch(...) {
		Free();
		throw;
	}

}

PipeWireInput::PipeWireInput(int remote_fd, uint32_t target_node_id, uint64_t target_serial,
							 unsigned int width, unsigned int height, unsigned int frame_rate) {

	m_node_id.clear();
	m_width = width;
	m_height = height;
	m_frame_width = 0;
	m_frame_height = 0;
	m_frame_rate = frame_rate;
	m_pixel_format = AV_PIX_FMT_NONE;
	m_colorspace = SWS_CS_DEFAULT;
	m_buffers = 4;
	m_use_remote = true;
	m_remote_fd = (remote_fd >= 0)? dup(remote_fd) : -1;
	m_target_node_id = target_node_id;
	m_target_serial = target_serial;
	m_context = nullptr;
	m_core = nullptr;

	m_loop = nullptr;
	m_stream = nullptr;

	if(m_remote_fd < 0) {
		Log::Error("[PipeWireInput::Init] " + Log::Translate("Logger", QT_TRANSLATE_NOOP("Logger", "Error: Invalid PipeWire remote file descriptor!")));
		throw PipeWireException();
	}
	if(m_width == 0 || m_height == 0) {
		Log::Error("[PipeWireInput::Init] " + Log::Translate("Logger", QT_TRANSLATE_NOOP("Logger", "Error: Width or height is zero!")));
		Free();
		throw PipeWireException();
	}
	if(m_width > SSR_MAX_IMAGE_SIZE || m_height > SSR_MAX_IMAGE_SIZE) {
		Log::Error("[PipeWireInput::Init] " + Log::Format(Log::Translate("Logger", QT_TRANSLATE_NOOP("Logger", "Error: Width or height is too large, the maximum width and height is %1!")), {Log::Str(SSR_MAX_IMAGE_SIZE)}));
		Free();
		throw PipeWireException();
	}
	if(m_width % 2 != 0 || m_height % 2 != 0) {
		Log::Error("[PipeWireInput::Init] " + Log::Translate("Logger", QT_TRANSLATE_NOOP("Logger", "Error: Width or height is not an even number!")));
		Free();
		throw PipeWireException();
	}

	try {
		Init();
	} catch(...) {
		Free();
		throw;
	}

}

PipeWireInput::~PipeWireInput() {
	StopCapture();

}


void PipeWireInput::StopCapture() {
	// tell the thread to stop
	if(m_thread.joinable()) {
		Log::Info("[PipeWireInput::~PipeWireInput] " + Log::Translate("Logger", QT_TRANSLATE_NOOP("Logger", "Stopping input thread ...")));
		m_should_stop = true;
		m_thread.join();
	}

	// free everything
	Free();
}

void PipeWireInput::GetCurrentSize(unsigned int *width, unsigned int *height) {
	std::lock_guard<std::mutex> lock(m_format_mutex);
	*width = (m_frame_width != 0)? m_frame_width : m_width;
	*height = (m_frame_height != 0)? m_frame_height : m_height;
}

bool PipeWireInput::WaitForFormat(unsigned int timeout_ms) {
	std::unique_lock<std::mutex> lock(m_format_mutex);
	if(!m_format_condition.wait_for(lock, std::chrono::milliseconds(timeout_ms), [this]() {
		return m_pixel_format != AV_PIX_FMT_NONE;
	}))
		return false;
	// If no frame shows up in time, fall back to the stream size.
	m_format_condition.wait_for(lock, std::chrono::milliseconds(2000), [this]() {
		return m_frame_width != 0;
	});
	return true;
}

double PipeWireInput::GetFPS() {
	int64_t timestamp = hrt_time_micro();
	uint32_t frame_counter = m_frame_counter;
	unsigned int time = timestamp - m_fps_last_timestamp;
	if(time > 500000) {
		unsigned int frames = frame_counter - m_fps_last_counter;
		m_fps_last_timestamp = timestamp;
		m_fps_last_counter = frame_counter;
		m_fps_current = (double) frames / ((double) time * 1.0e-6);
	}
	return m_fps_current;
}

void PipeWireInput::Init() {

	pw_init(nullptr, nullptr);

	m_loop = pw_main_loop_new(nullptr);
	if(!m_loop) {
		Log::Error("[PipeWireInput::Init] " + Log::Translate("Logger", QT_TRANSLATE_NOOP("Logger", "Error: Failed to create main loop!")));
		throw PipeWireException();
	}

	memset(&m_stream_events, 0, sizeof(m_stream_events));
	m_stream_events.version = PW_VERSION_STREAM_EVENTS;
	m_stream_events.process = &PipeWireInput::OnProcess;
	m_stream_events.param_changed = &PipeWireInput::OnParamChange;

	if(m_use_remote) {
		m_context = pw_context_new(pw_main_loop_get_loop(m_loop), nullptr, 0);
		if(!m_context) {
			Log::Error("[PipeWireInput::Init] " + Log::Translate("Logger", QT_TRANSLATE_NOOP("Logger", "Error: Failed to create PipeWire context!")));
			throw PipeWireException();
		}

		int remote_fd = m_remote_fd;
		m_remote_fd = -1;
		m_core = pw_context_connect_fd(m_context, remote_fd, nullptr, 0);
		if(!m_core) {
			Log::Error("[PipeWireInput::Init] " + Log::Translate("Logger", QT_TRANSLATE_NOOP("Logger", "Error: Failed to connect to the portal PipeWire remote!")));
			throw PipeWireException();
		}

		pw_properties *properties = pw_properties_new(
			PW_KEY_MEDIA_TYPE, "Video",
			PW_KEY_MEDIA_CATEGORY, "Capture",
			nullptr);
		if(m_target_serial != 0) {
			const std::string target = std::to_string((unsigned long long) m_target_serial);
			pw_properties_set(properties, PW_KEY_TARGET_OBJECT, target.c_str());
		}
		m_stream = pw_stream_new(m_core, "SimpleScreenRecorder Wayland", properties);
		if(m_stream)
			pw_stream_add_listener(m_stream, &m_stream_listener, &m_stream_events, this);
	} else {
		m_stream = pw_stream_new_simple(
			pw_main_loop_get_loop(m_loop),
			"SimpleScreenRecorder",
			pw_properties_new(
				PW_KEY_MEDIA_TYPE, "Video",
				PW_KEY_MEDIA_CATEGORY, "Capture",
				nullptr),
			&m_stream_events,
			this);
	}

	if(!m_stream) {
		Log::Error("[PipeWireInput::Init] " + Log::Translate("Logger", QT_TRANSLATE_NOOP("Logger", "Error: Failed to create stream!")));
		throw PipeWireException();
	}

	// pw_properties_set(props, PW_KEY_TARGET_OBJECT, argv[1]); // TODO

	uint8_t buffer[1024];
	spa_pod_builder b = SPA_POD_BUILDER_INIT(buffer, sizeof(buffer));

	struct spa_rectangle temp_size = SPA_RECTANGLE(m_width, m_height);
	struct spa_rectangle temp_size_min = SPA_RECTANGLE(2, 2);
	struct spa_rectangle temp_size_max = SPA_RECTANGLE(SSR_MAX_IMAGE_SIZE, SSR_MAX_IMAGE_SIZE);
	struct spa_fraction temp_framerate = SPA_FRACTION(m_frame_rate, 1);
	struct spa_fraction temp_framerate_min = SPA_FRACTION(0, 1);
	struct spa_fraction temp_framerate_max = SPA_FRACTION(1000, 1);

	const struct spa_pod *params[1];
	params[0] = (const struct spa_pod*) spa_pod_builder_add_object(&b,
		SPA_TYPE_OBJECT_Format, SPA_PARAM_EnumFormat,
		SPA_FORMAT_mediaType, SPA_POD_Id(SPA_MEDIA_TYPE_video),
		SPA_FORMAT_mediaSubtype, SPA_POD_Id(SPA_MEDIA_SUBTYPE_raw),
		SPA_FORMAT_VIDEO_format, SPA_POD_CHOICE_ENUM_Id(12,
			SPA_VIDEO_FORMAT_BGRx,
			SPA_VIDEO_FORMAT_BGRx,
			SPA_VIDEO_FORMAT_RGBx,
			SPA_VIDEO_FORMAT_BGRA,
			SPA_VIDEO_FORMAT_RGBA,
			SPA_VIDEO_FORMAT_BGR,
			SPA_VIDEO_FORMAT_RGB,
			SPA_VIDEO_FORMAT_Y444,
			SPA_VIDEO_FORMAT_Y42B,
			SPA_VIDEO_FORMAT_I420,
			SPA_VIDEO_FORMAT_YUY2,
			SPA_VIDEO_FORMAT_NV12),
		SPA_FORMAT_VIDEO_size, SPA_POD_CHOICE_RANGE_Rectangle(&temp_size, &temp_size_min, &temp_size_max),
		SPA_FORMAT_VIDEO_framerate, SPA_POD_CHOICE_RANGE_Fraction(&temp_framerate, &temp_framerate_min, &temp_framerate_max));

	uint32_t target_id = (m_use_remote && m_target_serial != 0)? PW_ID_ANY :
						 (m_use_remote? m_target_node_id : pw_properties_parse_int(m_node_id.c_str()));
	int res = pw_stream_connect(m_stream,
		PW_DIRECTION_INPUT,
		target_id,
		(pw_stream_flags) (PW_STREAM_FLAG_AUTOCONNECT | PW_STREAM_FLAG_MAP_BUFFERS),
		params, 1);
	if(res != 0) {
		Log::Error("[PipeWireInput::Init] " + Log::Translate("Logger", QT_TRANSLATE_NOOP("Logger", "Error: Failed to connect stream!")));
		throw PipeWireException();
	}

	// initialize frame counter
	m_frame_counter = 0;
	m_fps_last_timestamp = hrt_time_micro();
	m_fps_last_counter = 0;
	m_fps_current = 0.0;

	// start input thread
	m_should_stop = false;
	m_error_occurred = false;
	m_thread = std::thread(&PipeWireInput::InputThread, this);

}

void PipeWireInput::Free() {
	if(m_stream) {
		pw_stream_destroy(m_stream);
		m_stream = nullptr;
	}
	if(m_core) {
		pw_core_disconnect(m_core);
		m_core = nullptr;
	}
	if(m_context) {
		pw_context_destroy(m_context);
		m_context = nullptr;
	}
	if(m_loop) {
		pw_main_loop_destroy(m_loop);
		m_loop = nullptr;
	}
	if(m_remote_fd >= 0) {
		close(m_remote_fd);
		m_remote_fd = -1;
	}
	// PipeWire stays initialized for the lifetime of the process, for both backends.
	// pw_deinit() tears down library-wide state and isn't needed between recordings.
}

void PipeWireInput::InputThread() {
	try {
		Log::Info("[PipeWireInput::InputThread] " + Log::Translate("Logger", QT_TRANSLATE_NOOP("Logger", "Input thread started.")));

		struct pw_loop *loop = pw_main_loop_get_loop(m_loop);

		// Tell PipeWire which thread runs this loop. This is required around pw_loop_iterate().
		pw_loop_enter(loop);

		while(!m_should_stop) {
			int result = pw_loop_iterate(loop, 100);
			if(result < 0) {
				Log::Error("[PipewireInput::InputThread] " + Log::Format(Log::Translate("Logger", QT_TRANSLATE_NOOP("Logger", "Error in main loop: %1")), {Log::Str(spa_strerror(result))}));
				break;
			} else if(result == 0) {
				PushVideoPing(hrt_time_micro() - 100000);
			}
		}

		pw_loop_leave(loop);

		Log::Info("[PipeWireInput::InputThread] " + Log::Translate("Logger", QT_TRANSLATE_NOOP("Logger", "Input thread stopped.")));

	} catch(const std::exception& e) {
		m_error_occurred = true;
		Log::Error("[PipeWireInput::InputThread] " + Log::Format(Log::Translate("Logger", QT_TRANSLATE_NOOP("Logger", "Exception '%1' in input thread.")), {Log::Str(e.what())}));
	} catch(...) {
		m_error_occurred = true;
		Log::Error("[PipeWireInput::InputThread] " + Log::Translate("Logger", QT_TRANSLATE_NOOP("Logger", "Unknown exception in input thread.")));
	}
}

void PipeWireInput::OnProcess(void *userdata) {
	PipeWireInput *input = static_cast<PipeWireInput*>(userdata);
	pw_buffer *b;
	struct spa_buffer *buf;

	if((b = pw_stream_dequeue_buffer(input->m_stream)) == nullptr) {
		Log::Warning("[PipeWireInput::OnProcess] " + Log::Translate("Logger", QT_TRANSLATE_NOOP("Logger", "Warning: Failed to dequeue buffer!")));
		return;
	}

	buf = b->buffer;
	if(buf->n_datas == 0 || buf->datas[0].data == nullptr || (buf->datas[0].chunk->flags & SPA_CHUNK_FLAG_CORRUPTED)) {
		pw_stream_queue_buffer(input->m_stream, b);
		return;
	}

	int64_t timestamp = hrt_time_micro();
	++input->m_frame_counter;

	if(input->m_pixel_format == AV_PIX_FMT_NONE) {
		Log::Error("[PipeWireInput::OnProcess] " + Log::Translate("Logger", QT_TRANSLATE_NOOP("Logger", "Error: Unknown pixel format!")));
	} else {
		// Window capture can deliver a buffer that is larger than the window. The
		// VideoCrop metadata says which part of the buffer holds the actual content.
		unsigned int x = 0, y = 0, width = input->m_width, height = input->m_height;
		const AVPixFmtDescriptor *desc = av_pix_fmt_desc_get(input->m_pixel_format);
		spa_meta_region *crop = static_cast<spa_meta_region*>(spa_buffer_find_meta_data(buf, SPA_META_VideoCrop, sizeof(spa_meta_region)));
		if(crop != nullptr && spa_meta_region_is_valid(crop) && crop->region.position.x >= 0 && crop->region.position.y >= 0
				&& (unsigned int) crop->region.position.x < width && (unsigned int) crop->region.position.y < height) {
			// keep the origin aligned to the chroma subsampling grid
			x = (unsigned int) crop->region.position.x >> desc->log2_chroma_w << desc->log2_chroma_w;
			y = (unsigned int) crop->region.position.y >> desc->log2_chroma_h << desc->log2_chroma_h;
			// the encoders need even dimensions
			width = std::max(std::min<unsigned int>(crop->region.size.width, width - x) / 2 * 2, 2u);
			height = std::max(std::min<unsigned int>(crop->region.size.height, height - y) / 2 * 2, 2u);
		}
		{
			std::lock_guard<std::mutex> lock(input->m_format_mutex);
			input->m_frame_width = width;
			input->m_frame_height = height;
		}
		input->m_format_condition.notify_all();

		std::vector<const uint8_t*> image_data(buf->n_datas);
		std::vector<int> image_stride(buf->n_datas);
		for(size_t i = 0; i < buf->n_datas; ++i) {
			image_data[i] = (uint8_t*) buf->datas[i].data + buf->datas[i].chunk->offset % buf->datas[i].maxsize;
			image_stride[i] = buf->datas[i].chunk->stride;
			// move to the top-left corner of the cropped region
			const unsigned int plane_y = (i == 1 || i == 2)? y >> desc->log2_chroma_h : y;
			const int x_bytes = (x == 0)? 0 : av_image_get_linesize(input->m_pixel_format, x, i);
			image_data[i] += (ptrdiff_t) plane_y * image_stride[i] + x_bytes;
		}
		input->PushVideoFrame(
			width, height,
			image_data.data(), image_stride.data(),
			input->m_pixel_format, input->m_colorspace, timestamp);
	}

	pw_stream_queue_buffer(input->m_stream, b);
}

void PipeWireInput::OnParamChange(void *userdata, uint32_t id, const struct spa_pod *param) {
	PipeWireInput *input = static_cast<PipeWireInput*>(userdata);
	struct spa_video_info info;

	if(id != SPA_PARAM_Format || param == nullptr) {
		// Log::Error("[PipeWireInput::OnParamChange] " + Log::Translate("Logger", QT_TRANSLATE_NOOP("Logger", "Error: Not a format change!")));
		return;
	}

	if(spa_format_parse(param, &info.media_type, &info.media_subtype) < 0) {
		Log::Error("[PipeWireInput::OnParamChange] " + Log::Translate("Logger", QT_TRANSLATE_NOOP("Logger", "Error: Failed to parse format!")));
		return;
	}

	if(info.media_type != SPA_MEDIA_TYPE_video || info.media_subtype != SPA_MEDIA_SUBTYPE_raw) {
		Log::Error("[PipeWireInput::OnParamChange] " + Log::Translate("Logger", QT_TRANSLATE_NOOP("Logger", "Error: Invalid media type!")));
		return;
	}

	if(spa_format_video_raw_parse(param, &info.info.raw) < 0) {
		Log::Error("[PipeWireInput::OnParamChange] " + Log::Translate("Logger", QT_TRANSLATE_NOOP("Logger", "Error: Failed to parse video format!")));
		return;
	}

	AVPixelFormat pixel_format = AV_PIX_FMT_NONE;
	switch(info.info.raw.format) {
		case SPA_VIDEO_FORMAT_BGRx: pixel_format = AV_PIX_FMT_BGRA; break;
		case SPA_VIDEO_FORMAT_RGBx: pixel_format = AV_PIX_FMT_RGBA; break;
		case SPA_VIDEO_FORMAT_BGRA: pixel_format = AV_PIX_FMT_BGRA; break;
		case SPA_VIDEO_FORMAT_RGBA: pixel_format = AV_PIX_FMT_RGBA; break;
		case SPA_VIDEO_FORMAT_BGR: pixel_format = AV_PIX_FMT_BGR24; break;
		case SPA_VIDEO_FORMAT_RGB: pixel_format = AV_PIX_FMT_RGB24; break;
		case SPA_VIDEO_FORMAT_Y444: pixel_format = AV_PIX_FMT_YUV444P; break;
		case SPA_VIDEO_FORMAT_Y42B: pixel_format = AV_PIX_FMT_YUV422P; break;
		case SPA_VIDEO_FORMAT_I420: pixel_format = AV_PIX_FMT_YUV420P; break;
		case SPA_VIDEO_FORMAT_YUY2: pixel_format = AV_PIX_FMT_YUYV422; break;
		case SPA_VIDEO_FORMAT_NV12: pixel_format = AV_PIX_FMT_NV12; break;
		default: Log::Error("[PipeWireInput::OnParamChange] " + Log::Translate("Logger", QT_TRANSLATE_NOOP("Logger", "Error: Unknown pixel format!")));
	}
	{
		std::lock_guard<std::mutex> lock(input->m_format_mutex);
		input->m_width = info.info.raw.size.width;
		input->m_height = info.info.raw.size.height;
		input->m_pixel_format = pixel_format;
		input->m_frame_width = 0;
		input->m_frame_height = 0;
	}

	// ask the producer to attach the crop region to each buffer
	uint8_t buffer[256];
	spa_pod_builder b = SPA_POD_BUILDER_INIT(buffer, sizeof(buffer));
	const struct spa_pod *params[1];
	params[0] = (const struct spa_pod*) spa_pod_builder_add_object(&b,
		SPA_TYPE_OBJECT_ParamMeta, SPA_PARAM_Meta,
		SPA_PARAM_META_type, SPA_POD_Id(SPA_META_VideoCrop),
		SPA_PARAM_META_size, SPA_POD_Int(sizeof(struct spa_meta_region)));
	pw_stream_update_params(input->m_stream, params, 1);

	input->m_format_condition.notify_all();

	Log::Info("[PipeWireInput::OnParamChange] " + Log::Format(Log::Translate("Logger", QT_TRANSLATE_NOOP("Logger", "Video format: %1x%2 %3")), {Log::Str(info.info.raw.size.width), Log::Str(info.info.raw.size.height), Log::Str(spa_debug_type_find_name(spa_type_video_format, info.info.raw.format))}));

}

#endif
