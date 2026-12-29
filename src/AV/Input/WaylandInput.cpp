/*
Copyright (c) 2012-2020 Maarten Baert <maarten-baert@hotmail.com>

This file is part of SimpleScreenRecorder.

SimpleScreenRecorder is free software: you can redistribute it and/or modify
it under the terms of the GNU General Public License as published by
the Free Software Foundation, either version 3 of the License, or
(at your option) any later version.

This program is distributed in the hope that it will be useful,
but WITHOUT ANY WARRANTY; without even the implied warranty of
MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
GNU General Public License for more details.

You should have received a copy of the GNU General Public License
along with SimpleScreenRecorder.  If not, see <http://www.gnu.org/licenses/>.
*/

#include "WaylandInput.hpp"

#if SSR_USE_WAYLAND

#include "Log.hpp"


#include <stdexcept>
#include <unistd.h>

// implemented in rust-src/wayland_portal.rs
extern "C" {
struct SSRPortal {
	void *session;
	int remote_fd;
	uint32_t node_id;
	uint64_t serial;
	bool cursor_unavailable;
};
bool ssr_portal_open(bool record_cursor, SSRPortal* portal, char* error, size_t size);
void ssr_portal_close(void* session);
}

struct WaylandInput::PortalSession {
	void *session = NULL;
	int remote_fd = -1;
	uint32_t node_id = 0;
	uint64_t serial = 0;
	unsigned int width = 1920, height = 1080;

	PortalSession() = default;
	PortalSession(const PortalSession&) = delete;
	PortalSession& operator=(const PortalSession&) = delete;
	PortalSession(PortalSession&& other) noexcept
		: session(other.session), remote_fd(other.remote_fd), node_id(other.node_id), serial(other.serial), width(other.width), height(other.height) {
		other.session = NULL;
		other.remote_fd = -1;
	}
	~PortalSession() {
		if(remote_fd >= 0)
			close(remote_fd);
		ssr_portal_close(session);
	}
};

WaylandInput::PortalSession WaylandInput::CreatePortalSession(bool record_cursor) {
	SSRPortal portal;
	char error[512];
	if(!ssr_portal_open(record_cursor, &portal, error, sizeof(error))) {
		Log::Error("[WaylandInput::Portal] " + Log::Format(Log::Translate("Logger", QT_TRANSLATE_NOOP("Logger", "Error: %1")), {Log::Str(error)}));
		throw WaylandException();
	}
	PortalSession session;
	session.session = portal.session;
	session.remote_fd = portal.remote_fd;
	session.node_id = portal.node_id;
	session.serial = portal.serial;
	if(portal.cursor_unavailable)
		Log::Warning("[WaylandInput::Portal] " + Log::Translate("Logger", QT_TRANSLATE_NOOP("Logger", "Warning: This desktop portal cannot embed the cursor in the captured video.")));
	Log::Info("[WaylandInput::Portal] " + Log::Translate("Logger", QT_TRANSLATE_NOOP("Logger", "Connected to the Wayland screen capture portal.")));
	return session;
}

WaylandInput::WaylandInput(unsigned int frame_rate, bool record_cursor)
	: WaylandInput(CreatePortalSession(record_cursor), frame_rate) {
}

WaylandInput::WaylandInput(PortalSession session, unsigned int frame_rate)
	: PipeWireInput(session.remote_fd, session.node_id, session.serial,
				  session.width, session.height, frame_rate),
	  m_portal_session(new PortalSession(std::move(session))) {
	try {
		// PipeWireInput duplicated the descriptor before connecting the remote.
		// The session only needs to retain the portal session handle now.
		if(m_portal_session->remote_fd >= 0) {
			close(m_portal_session->remote_fd);
			m_portal_session->remote_fd = -1;
		}
		if(!WaitForFormat(15000)) {
			Log::Error("[WaylandInput::Init] " + Log::Translate("Logger", QT_TRANSLATE_NOOP("Logger", "Error: Timed out waiting for the desktop portal video format.")));
			throw WaylandException();
		}
		unsigned int width, height;
		GetCurrentSize(&width, &height);
		if(width == 0 || height == 0 || width > SSR_MAX_IMAGE_SIZE || height > SSR_MAX_IMAGE_SIZE)
			throw WaylandException();
		Log::Info("[WaylandInput::Init] " + Log::Format(Log::Translate("Logger", QT_TRANSLATE_NOOP("Logger", "Video format: %1x%2")), {Log::Str(width), Log::Str(height)}));
	} catch(...) {
		StopCapture();
		m_portal_session.reset();
		throw;
	}
}

WaylandInput::~WaylandInput() {
	// Stop the stream before closing the portal session that owns its remote.
	StopCapture();
	Log::Info("[WaylandInput::~WaylandInput] " + Log::Translate("Logger", QT_TRANSLATE_NOOP("Logger", "Closing portal session ...")));
	m_portal_session.reset();
	Log::Info("[WaylandInput::~WaylandInput] " + Log::Translate("Logger", QT_TRANSLATE_NOOP("Logger", "Portal session closed.")));
}

#endif
