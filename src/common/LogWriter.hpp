#pragma once
#include "Core.hpp"
#include <functional>

// The Qt-free part of the logger: terminal output, log file and stderr capture.
class LogWriter {

public:
	enum Type { TYPE_INFO, TYPE_WARNING, TYPE_ERROR, TYPE_STDERR };
	typedef std::function<void(Type, const std::string&)> Listener;

private:
	std::mutex m_mutex;
	Listener m_listener;
	int m_log_file, m_capture_pipe[2], m_original_stderr;
	std::thread m_capture_thread;

public:
	LogWriter(Listener listener);
	~LogWriter();

	void SetLogFile(const std::string& filename);
	void RedirectStderr();
	void Write(Type type, const std::string& str);
	void Shutdown(); // restores stderr and stops the capture thread

private:
	void Record(Type type, const std::string& str); // m_mutex must be locked
	void CaptureThread();

};
