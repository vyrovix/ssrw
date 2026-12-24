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
#include "Global.hpp"

#if SSR_USE_WAYLAND

#include "PipeWireInput.hpp"

#include <QDBusConnection>
#include <QVariantMap>

class WaylandPortalRequestWaiter : public QObject {
	Q_OBJECT

private:
	bool m_finished;
	uint m_response;
	QVariantMap m_results;

private slots:
	void OnResponse(uint response, QVariantMap results);

signals:
	void Completed();

public:
	WaylandPortalRequestWaiter();
	bool Wait(const QDBusConnection& bus, const QString& request_path, QVariantMap* results, QString* error);
};

// Wayland screen capture is negotiated through the desktop's XDG ScreenCast
// portal. The resulting PipeWire stream is handled by PipeWireInput, so frames
// enter the same VideoSource/shared-frame path as every other video backend.
class WaylandInput : public PipeWireInput {
private:
	struct PortalSession;
	std::unique_ptr<PortalSession> m_portal_session;

	static PortalSession CreatePortalSession(bool record_cursor);
	WaylandInput(PortalSession session, unsigned int frame_rate);

public:
	WaylandInput(unsigned int frame_rate, bool record_cursor);
	~WaylandInput();
};

#endif
