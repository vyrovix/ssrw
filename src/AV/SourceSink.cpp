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

#include "SourceSink.hpp"

#include <cstddef>
#include <cstring>
#include <stdexcept>

BaseSource::BaseSource() {
}
BaseSource::~BaseSource() {
	SharedLock lock(&m_shared_data);
	for(SinkData &s : lock->m_sinks) {
		s.sink->m_source = NULL;
	}
}

BaseSink::BaseSink() {
	m_source = NULL;
	m_priority = 0;
}
BaseSink::~BaseSink() {
	// Classes that inherit a sink should disconnect themselves in the destructor before doing anything else,
	// otherwise inputs may try to send data to partially destructed sinks.
	assert(m_source == NULL);
}
void BaseSink::ConnectBaseSource(BaseSource* source, int priority) {
	if(m_source == source && m_priority == priority)
		return;
	if(m_source != NULL) {
		BaseSource::SharedLock lock(&m_source->m_shared_data);
		for(auto it = lock->m_sinks.begin(); it != lock->m_sinks.end(); ++it) {
			if(it->sink == this) {
				lock->m_sinks.erase(it);
				break;
			}
		}
	}
	m_source = source;
	if(m_source != NULL) {
		BaseSource::SharedLock lock(&m_source->m_shared_data);
		BaseSource::SinkData data(this, priority);
		auto it = std::upper_bound(lock->m_sinks.begin(), lock->m_sinks.end(), data);
		lock->m_sinks.insert(it, data);
	}
}

int64_t VideoSource::CalculateNextVideoTimestamp() {
	SharedLock lock(&m_shared_data);
	for(SinkData &s : lock->m_sinks) {
		int64_t timestamp = static_cast<VideoSink*>(s.sink)->GetNextVideoTimestamp();
		if(timestamp != SINK_TIMESTAMP_NONE)
			return timestamp;
	}
	return SINK_TIMESTAMP_NONE;
}

void VideoSource::PushVideoFrame(unsigned int width, unsigned int height, const uint8_t* const* data, const int* stride, AVPixelFormat format, int colorspace, int64_t timestamp) {
	std::shared_ptr<CapturedVideoFrame> captured_frame = std::make_shared<CapturedVideoFrame>();
	captured_frame->m_width = width;
	captured_frame->m_height = height;
	captured_frame->m_format = format;
	captured_frame->m_colorspace = colorspace;
	captured_frame->m_timestamp = timestamp;
	captured_frame->m_strides.fill(0);

	// Describe the formats currently produced by the capture backends. The
	// copied rows are tightly packed, so consumers do not inherit any backend
	// padding or negative-stride conventions.
	std::array<size_t, AV_NUM_DATA_POINTERS> row_bytes = {};
	std::array<size_t, AV_NUM_DATA_POINTERS> plane_rows = {};
	switch(format) {
		case AV_PIX_FMT_PAL8:
			// The X11 capture backend currently exposes only the indexed plane.
			row_bytes[0] = width; plane_rows[0] = height;
			break;
		case AV_PIX_FMT_RGB565:
		case AV_PIX_FMT_RGB555:
		case AV_PIX_FMT_YUYV422:
			row_bytes[0] = (size_t) width * 2; plane_rows[0] = height;
			break;
		case AV_PIX_FMT_BGR24:
		case AV_PIX_FMT_RGB24:
			row_bytes[0] = (size_t) width * 3; plane_rows[0] = height;
			break;
		case AV_PIX_FMT_BGRA:
		case AV_PIX_FMT_RGBA:
		case AV_PIX_FMT_ABGR:
		case AV_PIX_FMT_ARGB:
			row_bytes[0] = (size_t) width * 4; plane_rows[0] = height;
			break;
		case AV_PIX_FMT_YUV444P:
			for(unsigned int p = 0; p < 3; ++p) {
				row_bytes[p] = width;
				plane_rows[p] = height;
			}
			break;
		case AV_PIX_FMT_YUV422P:
			row_bytes[0] = width; plane_rows[0] = height;
			row_bytes[1] = row_bytes[2] = (width + 1) / 2;
			plane_rows[1] = plane_rows[2] = height;
			break;
		case AV_PIX_FMT_YUV420P:
			row_bytes[0] = width; plane_rows[0] = height;
			row_bytes[1] = row_bytes[2] = (width + 1) / 2;
			plane_rows[1] = plane_rows[2] = (height + 1) / 2;
			break;
		case AV_PIX_FMT_NV12:
			row_bytes[0] = width; plane_rows[0] = height;
			row_bytes[1] = ((size_t) width + 1) / 2 * 2;
			plane_rows[1] = (height + 1) / 2;
			break;
		default:
			throw std::runtime_error("Unsupported pixel format in shared capture buffer");
	}

	for(unsigned int p = 0; p < AV_NUM_DATA_POINTERS; ++p) {
		if(row_bytes[p] == 0 || plane_rows[p] == 0 || data[p] == NULL)
			continue;

		if(row_bytes[p] > (size_t) std::numeric_limits<int>::max())
			throw std::length_error("Captured video row is too large");
		if(plane_rows[p] > std::numeric_limits<size_t>::max() / row_bytes[p])
			throw std::length_error("Captured video plane is too large");

		const size_t plane_size = row_bytes[p] * plane_rows[p];
		captured_frame->m_planes[p].resize(plane_size);
		captured_frame->m_strides[p] = (int) row_bytes[p];

		int64_t source_stride = (stride != NULL)? stride[p] : (int64_t) row_bytes[p];
		if(source_stride == 0)
			source_stride = (int64_t) row_bytes[p];
		uint64_t absolute_stride = (source_stride < 0)? (uint64_t) -source_stride : (uint64_t) source_stride;
		if(absolute_stride < row_bytes[p])
			throw std::runtime_error("Captured video stride is smaller than its pixel row");

		for(size_t y = 0; y < plane_rows[p]; ++y) {
			const uint8_t *source_row = data[p] + (std::ptrdiff_t) y * (std::ptrdiff_t) source_stride;
			uint8_t *destination_row = captured_frame->m_planes[p].data() + y * row_bytes[p];
			std::memcpy(destination_row, source_row, row_bytes[p]);
		}
	}

	std::shared_ptr<const CapturedVideoFrame> shared_frame = captured_frame;
	SharedLock lock(&m_shared_data);
	for(SinkData &s : lock->m_sinks) {
		static_cast<VideoSink*>(s.sink)->ReadVideoFrame(shared_frame);
	}
}

void VideoSource::PushVideoPing(int64_t timestamp) {
	SharedLock lock(&m_shared_data);
	for(SinkData &s : lock->m_sinks) {
		static_cast<VideoSink*>(s.sink)->ReadVideoPing(timestamp);
	}
}

void AudioSource::PushAudioSamples(unsigned int channels, unsigned int sample_rate, AVSampleFormat format, unsigned int sample_count, const uint8_t* data, int64_t timestamp) {
	if(sample_count == 0)
		return;

	size_t bytes_per_sample = 0;
	switch(format) {
		case AV_SAMPLE_FMT_S16: bytes_per_sample = sizeof(int16_t); break;
		case AV_SAMPLE_FMT_S32: bytes_per_sample = sizeof(int32_t); break;
		case AV_SAMPLE_FMT_FLT: bytes_per_sample = sizeof(float); break;
		default: throw std::runtime_error("Unsupported sample format in shared capture buffer");
	}
	if(channels == 0 || sample_count > std::numeric_limits<size_t>::max() / channels / bytes_per_sample)
		throw std::length_error("Captured audio block is too large");
	const size_t data_size = (size_t) sample_count * channels * bytes_per_sample;
	if(data == NULL)
		throw std::runtime_error("Captured audio block has no data");

	std::shared_ptr<CapturedAudioSamples> captured_samples = std::make_shared<CapturedAudioSamples>();
	captured_samples->m_channels = channels;
	captured_samples->m_sample_rate = sample_rate;
	captured_samples->m_sample_count = sample_count;
	captured_samples->m_format = format;
	captured_samples->m_timestamp = timestamp;
	captured_samples->m_data.resize(data_size);
	std::memcpy(captured_samples->m_data.data(), data, data_size);

	std::shared_ptr<const CapturedAudioSamples> shared_samples = captured_samples;
	SharedLock lock(&m_shared_data);
	for(SinkData &s : lock->m_sinks) {
		static_cast<AudioSink*>(s.sink)->ReadAudioSamples(shared_samples);
	}
}

void AudioSource::PushAudioHole() {
	SharedLock lock(&m_shared_data);
	for(SinkData &s : lock->m_sinks) {
		static_cast<AudioSink*>(s.sink)->ReadAudioHole();
	}
}
