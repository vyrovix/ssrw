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

#include "Logger.hpp"

#include <QDBusArgument>
#include <QDBusError>
#include <QDBusMessage>
#include <QDBusObjectPath>
#include <QDBusUnixFileDescriptor>
#include <QDBusVariant>
#include <QEventLoop>
#include <QTimer>

#include <stdexcept>
#include <unistd.h>

namespace {

static const char *PORTAL_SERVICE = "org.freedesktop.portal.Desktop";
static const char *PORTAL_PATH = "/org/freedesktop/portal/desktop";
static const char *SCREENCAST_INTERFACE = "org.freedesktop.portal.ScreenCast";
static const char *REQUEST_INTERFACE = "org.freedesktop.portal.Request";
static const char *SESSION_INTERFACE = "org.freedesktop.portal.Session";

static std::atomic<uint64_t> g_portal_request_counter(0);

QString NewPortalToken(const QString& prefix) {
	return prefix + "_" + QString::number((qulonglong) getpid()) + "_" +
			QString::number((qulonglong) ++g_portal_request_counter);
}

QDBusMessage CallPortalAt(const QDBusConnection& bus, const QString& object_path,
						  const char *interface_name, const char *method,
						  const QList<QVariant>& arguments = QList<QVariant>()) {
	QDBusMessage call = QDBusMessage::createMethodCall(QString::fromLatin1(PORTAL_SERVICE), object_path,
			QString::fromLatin1(interface_name), QString::fromLatin1(method));
	call.setArguments(arguments);
	QDBusMessage reply = bus.call(call, QDBus::BlockWithGui);
	if(reply.type() == QDBusMessage::ErrorMessage) {
		throw std::runtime_error(QString("%1: %2").arg(QString::fromLatin1(method), reply.errorMessage()).toStdString());
	}
	return reply;
}

QDBusMessage CallPortal(const QDBusConnection& bus, const char *interface_name,
						const char *method, const QList<QVariant>& arguments = QList<QVariant>()) {
	return CallPortalAt(bus, QString::fromLatin1(PORTAL_PATH), interface_name, method, arguments);
}

bool GetPortalUIntProperty(const QDBusConnection& bus, const QString& property, uint *value) {
	QList<QVariant> arguments;
	arguments << QVariant(QString::fromLatin1(SCREENCAST_INTERFACE)) << QVariant(property);
	QDBusMessage reply = CallPortal(bus, "org.freedesktop.DBus.Properties", "Get", arguments);
	if(reply.arguments().size() != 1)
		return false;
	QDBusVariant variant = qvariant_cast<QDBusVariant>(reply.arguments().at(0));
	*value = variant.variant().toUInt();
	return true;
}

QVariantMap WaitForPortalRequest(const QDBusConnection& bus, const QDBusObjectPath& request_path) {
	WaylandPortalRequestWaiter waiter;
	QVariantMap results;
	QString error;
	if(!waiter.Wait(bus, request_path.path(), &results, &error)) {
		Logger::LogError("[WaylandInput::Portal] " + Logger::tr("Error: %1").arg(error));
		throw WaylandException();
	}
	return results;
}

uint32_t ReadPortalStream(QVariantMap& results, uint64_t *serial) {
	auto it = results.constFind("streams");
	if(it == results.constEnd())
		throw std::runtime_error("The ScreenCast portal returned no PipeWire streams.");

	// Must be const: on a non-const QDBusArgument, beginStructure(), endStructure()
	// and endArray() select the overloads for writing instead of reading.
	const QDBusArgument stream_array = qvariant_cast<QDBusArgument>(*it);
	if(stream_array.currentType() != QDBusArgument::ArrayType)
		throw std::runtime_error("The ScreenCast portal returned an invalid PipeWire stream list.");

	uint32_t node_id = 0;
	*serial = 0;
	bool found_stream = false;
	stream_array.beginArray();
	while(!stream_array.atEnd()) {
		uint32_t current_node_id = 0;
		QVariantMap properties;
		stream_array.beginStructure();
		stream_array >> current_node_id;
		stream_array >> properties;
		stream_array.endStructure();
		if(!found_stream) {
			node_id = current_node_id;
			*serial = properties.value("pipewire-serial").toULongLong();
			found_stream = true;
		}
	}
	stream_array.endArray();
	if(!found_stream || node_id == 0)
		throw std::runtime_error("The ScreenCast portal did not return a valid PipeWire stream.");
	return node_id;
}

} // namespace

WaylandPortalRequestWaiter::WaylandPortalRequestWaiter() {
	m_finished = false;
	m_response = 2;
}

void WaylandPortalRequestWaiter::OnResponse(uint response, QVariantMap results) {
	m_response = response;
	m_results = results;
	m_finished = true;
	emit Completed();
}

bool WaylandPortalRequestWaiter::Wait(const QDBusConnection& bus, const QString& request_path,
									  QVariantMap* results, QString* error) {
	// QDBusConnection::connect() and disconnect() are non-const. Copies are handles
	// to the same underlying connection, so use a local one.
	QDBusConnection connection(bus);
	if(!connection.connect(QString::fromLatin1(PORTAL_SERVICE), request_path,
					QString::fromLatin1(REQUEST_INTERFACE), QStringLiteral("Response"),
					this, SLOT(OnResponse(uint,QVariantMap)))) {
		*error = Logger::tr("Could not subscribe to the desktop portal response.");
		return false;
	}

	QEventLoop event_loop;
	QTimer timeout;
	timeout.setSingleShot(true);
	connect(this, SIGNAL(Completed()), &event_loop, SLOT(quit()));
	connect(&timeout, SIGNAL(timeout()), &event_loop, SLOT(quit()));
	timeout.start(120000);
	if(!m_finished)
		event_loop.exec();
	timeout.stop();
	connection.disconnect(QString::fromLatin1(PORTAL_SERVICE), request_path,
						  QString::fromLatin1(REQUEST_INTERFACE), QStringLiteral("Response"),
						  this, SLOT(OnResponse(uint,QVariantMap)));

	if(!m_finished) {
		*error = Logger::tr("The desktop portal did not respond within two minutes.");
		return false;
	}
	if(m_response != 0) {
		*error = (m_response == 1)? Logger::tr("Screen capture was cancelled.") : Logger::tr("The desktop portal rejected the screen capture request.");
		return false;
	}
	*results = m_results;
	return true;
}

struct WaylandInput::PortalSession {
	QDBusConnection bus;
	QString session_handle;
	int remote_fd;
	uint32_t node_id;
	uint64_t serial;
	unsigned int width, height;

	PortalSession()
		: bus(QDBusConnection::sessionBus()), remote_fd(-1), node_id(0), serial(0), width(1920), height(1080) {}

	PortalSession(const PortalSession&) = delete;
	PortalSession& operator=(const PortalSession&) = delete;

	PortalSession(PortalSession&& other) noexcept
		: bus(other.bus), session_handle(std::move(other.session_handle)), remote_fd(other.remote_fd),
		  node_id(other.node_id), serial(other.serial), width(other.width), height(other.height) {
		other.remote_fd = -1;
		other.session_handle.clear();
	}

	~PortalSession() {
		if(remote_fd >= 0)
			close(remote_fd);
		if(!session_handle.isEmpty() && bus.isConnected()) {
			// Don't wait for a reply: this runs on the GUI thread while the input is being destroyed.
			bus.call(QDBusMessage::createMethodCall(QString::fromLatin1(PORTAL_SERVICE), session_handle,
					QString::fromLatin1(SESSION_INTERFACE), QStringLiteral("Close")), QDBus::NoBlock);
		}
	}
};

WaylandInput::PortalSession WaylandInput::CreatePortalSession(bool record_cursor) {
	PortalSession session;
	if(!session.bus.isConnected())
		throw WaylandException();

	QDBusConnection::ConnectionCapabilities capabilities = session.bus.connectionCapabilities();
	if(!capabilities.testFlag(QDBusConnection::UnixFileDescriptorPassing)) {
		Logger::LogError("[WaylandInput::Portal] " + Logger::tr("Error: D-Bus file descriptor passing is not available."));
		throw WaylandException();
	}

	uint portal_version = 1;
	uint available_sources = 1;
	uint available_cursors = 1;
	GetPortalUIntProperty(session.bus, QStringLiteral("version"), &portal_version);
	GetPortalUIntProperty(session.bus, QStringLiteral("AvailableSourceTypes"), &available_sources);
	if(portal_version >= 2)
		GetPortalUIntProperty(session.bus, QStringLiteral("AvailableCursorModes"), &available_cursors);

	uint source_types = available_sources & 3u; // monitors and windows; do not request virtual monitors.
	if(source_types == 0) {
		Logger::LogError("[WaylandInput::Portal] " + Logger::tr("Error: The desktop portal does not expose a monitor or window source."));
		throw WaylandException();
	}

	QVariantMap create_options;
	create_options.insert(QStringLiteral("handle_token"), NewPortalToken(QStringLiteral("ssrw_create")));
	create_options.insert(QStringLiteral("session_handle_token"), NewPortalToken(QStringLiteral("ssrw_session")));
	QList<QVariant> create_arguments;
	create_arguments << QVariant::fromValue(create_options);
	QDBusMessage create_reply = CallPortal(session.bus, SCREENCAST_INTERFACE, "CreateSession", create_arguments);
	if(create_reply.arguments().size() != 1)
		throw std::runtime_error("The ScreenCast portal returned an invalid CreateSession response.");
	QDBusObjectPath create_request = qvariant_cast<QDBusObjectPath>(create_reply.arguments().at(0));
	QVariantMap create_results = WaitForPortalRequest(session.bus, create_request);
	const QVariant session_handle = create_results.value(QStringLiteral("session_handle"));
	if(session_handle.userType() == qMetaTypeId<QDBusObjectPath>())
		session.session_handle = qvariant_cast<QDBusObjectPath>(session_handle).path();
	else
		session.session_handle = session_handle.toString(); // The portal's original API used a string for this object path.
	if(session.session_handle.isEmpty())
		throw std::runtime_error("The ScreenCast portal did not return a session handle.");

	QVariantMap source_options;
	source_options.insert(QStringLiteral("handle_token"), NewPortalToken(QStringLiteral("ssrw_sources")));
	source_options.insert(QStringLiteral("types"), source_types);
	source_options.insert(QStringLiteral("multiple"), false);
	if(portal_version >= 2) {
		uint cursor_mode = record_cursor? 2u : 1u; // embedded or hidden
		if((available_cursors & cursor_mode) != 0) {
			source_options.insert(QStringLiteral("cursor_mode"), cursor_mode);
		} else if(record_cursor) {
			Logger::LogWarning("[WaylandInput::Portal] " + Logger::tr("Warning: This desktop portal cannot embed the cursor in the captured video."));
		}
	}
	QList<QVariant> source_arguments;
	source_arguments << QVariant::fromValue(QDBusObjectPath(session.session_handle)) << QVariant::fromValue(source_options);
	QDBusMessage source_reply = CallPortal(session.bus, SCREENCAST_INTERFACE, "SelectSources", source_arguments);
	if(source_reply.arguments().size() != 1)
		throw std::runtime_error("The ScreenCast portal returned an invalid SelectSources response.");
	QDBusObjectPath source_request = qvariant_cast<QDBusObjectPath>(source_reply.arguments().at(0));
	WaitForPortalRequest(session.bus, source_request);

	QVariantMap start_options;
	start_options.insert(QStringLiteral("handle_token"), NewPortalToken(QStringLiteral("ssrw_start")));
	QList<QVariant> start_arguments;
	start_arguments << QVariant::fromValue(QDBusObjectPath(session.session_handle))
					<< QVariant(QString()) << QVariant::fromValue(start_options);
	QDBusMessage start_reply = CallPortal(session.bus, SCREENCAST_INTERFACE, "Start", start_arguments);
	if(start_reply.arguments().size() != 1)
		throw std::runtime_error("The ScreenCast portal returned an invalid Start response.");
	QDBusObjectPath start_request = qvariant_cast<QDBusObjectPath>(start_reply.arguments().at(0));
	QVariantMap start_results = WaitForPortalRequest(session.bus, start_request);
	session.node_id = ReadPortalStream(start_results, &session.serial);

	QList<QVariant> remote_arguments;
	remote_arguments << QVariant::fromValue(QDBusObjectPath(session.session_handle))
					 << QVariant::fromValue(QVariantMap());
	QDBusMessage remote_reply = CallPortal(session.bus, SCREENCAST_INTERFACE, "OpenPipeWireRemote", remote_arguments);
	if(remote_reply.arguments().size() != 1)
		throw std::runtime_error("The ScreenCast portal returned an invalid PipeWire remote descriptor.");
	QDBusUnixFileDescriptor remote_descriptor = qvariant_cast<QDBusUnixFileDescriptor>(remote_reply.arguments().at(0));
	if(!remote_descriptor.isValid())
		throw std::runtime_error("The ScreenCast portal returned an invalid PipeWire remote descriptor.");
	session.remote_fd = dup(remote_descriptor.fileDescriptor());
	if(session.remote_fd < 0)
		throw std::runtime_error("Could not duplicate the portal PipeWire remote descriptor.");

	Logger::LogInfo("[WaylandInput::Portal] " + Logger::tr("Connected to the Wayland screen capture portal."));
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
			Logger::LogError("[WaylandInput::Init] " + Logger::tr("Error: Timed out waiting for the desktop portal video format."));
			throw WaylandException();
		}
		unsigned int width, height;
		GetCurrentSize(&width, &height);
		if(width == 0 || height == 0 || width > SSR_MAX_IMAGE_SIZE || height > SSR_MAX_IMAGE_SIZE)
			throw WaylandException();
		Logger::LogInfo("[WaylandInput::Init] " + Logger::tr("Video format: %1x%2").arg(width).arg(height));
	} catch(...) {
		StopCapture();
		m_portal_session.reset();
		throw;
	}
}

WaylandInput::~WaylandInput() {
	// Stop the stream before closing the portal session that owns its remote.
	StopCapture();
	Logger::LogInfo("[WaylandInput::~WaylandInput] " + Logger::tr("Closing portal session ..."));
	m_portal_session.reset();
	Logger::LogInfo("[WaylandInput::~WaylandInput] " + Logger::tr("Portal session closed."));
}

#endif
