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

#include "Logger.hpp"
#include "Log.hpp"

Logger *Logger::s_instance = NULL;

static void LogString(LogWriter& writer, LogWriter::Type type, const QString& str) {
	writer.Write(type, str.toLocal8Bit().toStdString());
}

Logger::Logger()
	: m_writer([this](LogWriter::Type type, const std::string& str) {
		emit NewLine(static_cast<enum_type>(type), QString::fromLocal8Bit(str.data(), str.size()));
	}) {
	assert(s_instance == NULL);
	qRegisterMetaType<enum_type>();
	s_instance = this;
}

Logger::~Logger() {
	assert(s_instance == this);
	s_instance = NULL;
	m_writer.Shutdown();
}

void Logger::SetLogFile(const QString& filename) {
	m_writer.SetLogFile(QFile::encodeName(filename).toStdString());
}

void Logger::RedirectStderr() {
	m_writer.RedirectStderr();
}

void Logger::LogInfo(const QString& str) {
	assert(s_instance != NULL);
	LogString(s_instance->m_writer, LogWriter::TYPE_INFO, str);
}

void Logger::LogWarning(const QString& str) {
	assert(s_instance != NULL);
	LogString(s_instance->m_writer, LogWriter::TYPE_WARNING, str);
}

void Logger::LogError(const QString& str) {
	assert(s_instance != NULL);
	LogString(s_instance->m_writer, LogWriter::TYPE_ERROR, str);
}

namespace Log {
void Info(const std::string& str) { Logger::LogInfo(QString::fromLocal8Bit(str.c_str())); }
void Warning(const std::string& str) { Logger::LogWarning(QString::fromLocal8Bit(str.c_str())); }
void Error(const std::string& str) { Logger::LogError(QString::fromLocal8Bit(str.c_str())); }
std::string Translate(const char* context, const char* text, const char* comment) {
	return QCoreApplication::translate(context, text, comment).toLocal8Bit().toStdString();
}
}
