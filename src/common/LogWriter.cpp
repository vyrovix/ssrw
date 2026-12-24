#include "LogWriter.hpp"
#include "QueueBuffer.hpp"
#include <cerrno>
#include <climits>

static std::string LogFormatTime() {
	timespec ts;
	clock_gettime(CLOCK_REALTIME, &ts);
	tm local;
	localtime_r(&ts.tv_sec, &local);
	char date[32], result[48];
	strftime(date, sizeof(date), "%Y-%m-%d %H:%M:%S", &local);
	snprintf(result, sizeof(result), "%s.%03d", date, (int) (ts.tv_nsec / 1000000));
	return result;
}

static void WriteAll(int fd, const std::string& data) {
	ssize_t res = write(fd, data.data(), data.size());
	(void) res;
}

LogWriter::LogWriter(Listener listener)
	: m_listener(std::move(listener)), m_log_file(-1), m_capture_pipe{-1, -1}, m_original_stderr(-1) {}

LogWriter::~LogWriter() {
	Shutdown();
	if(m_log_file != -1)
		close(m_log_file);
}

void LogWriter::SetLogFile(const std::string& filename) {
	assert(m_log_file == -1);
	m_log_file = open(filename.c_str(), O_WRONLY | O_CREAT | O_APPEND | O_CLOEXEC, 0666);
}

void LogWriter::RedirectStderr() {
	assert(m_capture_pipe[0] == -1 && m_original_stderr == -1);
	if(pipe2(m_capture_pipe, O_CLOEXEC) != 0)
		throw std::runtime_error("Failed to create capture pipe");
	m_original_stderr = dup(2); // copy stderr
	dup2(m_capture_pipe[1], 2); // redirect stderr
	m_capture_thread = std::thread(&LogWriter::CaptureThread, this);
}

void LogWriter::Write(Type type, const std::string& str) {
	std::lock_guard<std::mutex> lock(m_mutex);
	const char *color = (type == TYPE_WARNING)? "\033[1;33m" : (type == TYPE_ERROR)? "\033[1;31m" : "";
	std::string end = (type == TYPE_INFO)? "\n" : "\033[0m\n";
	WriteAll((m_original_stderr == -1)? 2 : m_original_stderr, color + str + end);
	Record(type, str);
}

void LogWriter::Record(Type type, const std::string& str) {
	if(m_log_file != -1) {
		const char *tag = (type == TYPE_INFO)? " (I) " : (type == TYPE_WARNING)? " (W) " : (type == TYPE_ERROR)? " (E) " : " (S) ";
		WriteAll(m_log_file, LogFormatTime() + tag + str + "\n");
	}
	if(m_listener)
		m_listener(type, str);
}

void LogWriter::Shutdown() {
	if(m_original_stderr != -1)
		dup2(m_original_stderr, 2); // restore stderr
	if(m_capture_pipe[1] != -1)
		close(m_capture_pipe[1]); // close write end of pipe
	if(m_capture_thread.joinable())
		m_capture_thread.join();
	if(m_capture_pipe[0] != -1)
		close(m_capture_pipe[0]);
	if(m_original_stderr != -1)
		close(m_original_stderr);
	m_capture_pipe[0] = m_capture_pipe[1] = m_original_stderr = -1;
}

void LogWriter::CaptureThread() {
	QueueBuffer<char> buffer;
	size_t pos = 0;
	for( ; ; ) {
		ssize_t num;
		do {
			num = read(m_capture_pipe[0], buffer.Reserve(PIPE_BUF), PIPE_BUF);
		} while(num == -1 && errno == EINTR);
		if(num <= 0)
			break;
		buffer.Push(num);
		while(pos < buffer.GetSize()) {
			if(buffer[pos] == '\n') {
				std::lock_guard<std::mutex> lock(m_mutex);
				std::string str(buffer.GetData(), pos);
				WriteAll(m_original_stderr, "\033[2m" + str + "\033[0m\n");
				Record(TYPE_STDERR, str);
				buffer.Pop(pos + 1);
				pos = 0;
			} else {
				++pos;
			}
		}
	}
}
