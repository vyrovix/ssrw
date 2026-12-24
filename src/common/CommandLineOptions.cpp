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

#include "CommandLineOptions.hpp"

#include "Logger.hpp"
#include "OptionParser.hpp"

CommandLineOptions *CommandLineOptions::s_instance = NULL;

void PrintOptionHelp() {
	Logger::LogInfo(OPTION_HELP);
}

QString DefaultSettingsFile() {
	return GetApplicationUserDir() + "/settings.conf";
}

QString DefaultLogFile() {

	// delete old log files
	QDateTime now = QDateTime::currentDateTime();
	QDir dir(GetApplicationUserDir("logs"));
	dir.setFilter(QDir::Files | QDir::NoDotAndDotDot);
	dir.setNameFilters(QStringList("log-*.txt"));
	for(QFileInfo fileinfo : dir.entryInfoList()) {
		if(fileinfo.lastModified().daysTo(now) > 30) {
			QFile(fileinfo.filePath()).remove();
		}
	}

	// create new log file
	return dir.path() + "/log-" + now.toString("yyyy-MM-dd_hh.mm.ss") + ".txt";

}

QString DefaultStatsFile() {
	return "/dev/shm/simplescreenrecorder-stats-" + QString::number(QCoreApplication::applicationPid());
}

CommandLineOptions::CommandLineOptions() {
	assert(s_instance == NULL);

	// default values
	m_settings_file = DefaultSettingsFile();
	m_log_file = QString();
	m_stats_file = QString();
	m_redirect_stderr = true;
	m_systray = true;
	m_start_hidden = false;
	m_start_recording = false;
	m_activate_schedule = false;
	m_sync_diagram = false;
	m_benchmark = false;
	m_gui = true;

	s_instance = this;
}

CommandLineOptions::~CommandLineOptions() {
	assert(s_instance == this);
	s_instance = NULL;
}

void CommandLineOptions::Parse() {

	// read command-line arguments
	QStringList args = QCoreApplication::arguments();
	for(int i = 1; i < args.count(); ++i) {
		ParsedOption parsed = ParseOption(args[i].toStdString());
		QString name = QString::fromStdString(parsed.name);
		QString value = QString::fromStdString(parsed.value);

		if(parsed.error != OptionError::Ok) {
			QString message;
			switch(parsed.error) {
			case OptionError::UnknownOption:
				message = Logger::tr("Error: Unknown command-line option '%1'!");
				break;
			case OptionError::UnknownArgument:
				message = Logger::tr("Error: Unknown command-line argument '%1'!");
				break;
			case OptionError::NeedsValue:
				message = Logger::tr("Error: Command-line option '%1' requires a value!");
				break;
			case OptionError::TakesNoValue:
				message = Logger::tr("Error: Command-line option '%1' does not take a value!");
				break;
			case OptionError::Ok:
				break;
			}
			Logger::LogError("[CommandLineOptions::Parse] " + message.arg(name));
			PrintOptionHelp();
			throw CommandLineException();
		}

		switch(parsed.id) {
		case OptionId::Help: PrintOptionHelp(); m_gui = false; break;
		case OptionId::Version: Logger::LogInfo(GetVersionInfo()); m_gui = false; break;
		case OptionId::SettingsFile: m_settings_file = value; break;
		case OptionId::LogFile: m_log_file = parsed.has_value? value : DefaultLogFile(); break;
		case OptionId::StatsFile: m_stats_file = parsed.has_value? value : DefaultStatsFile(); break;
		case OptionId::NoRedirectStderr: m_redirect_stderr = false; break;
		case OptionId::NoSysTray: m_systray = false; break;
		case OptionId::StartHidden: m_start_hidden = true; break;
		case OptionId::StartRecording: m_start_recording = true; break;
		case OptionId::ActivateSchedule: m_activate_schedule = true; break;
		case OptionId::SyncDiagram: m_sync_diagram = true; break;
		case OptionId::Benchmark: m_benchmark = true; m_gui = false; break;
		case OptionId::Unknown: break;
		}
	}

}

// see definition of AV_VERSION_INT() in libavutil/version.h
inline QString av_version(unsigned int ver) {
	return QString::number((ver >> 16) & 0xff) + "." + QString::number((ver >> 8) & 0xff) + "." + QString::number(ver & 0xff);
}

QString GetVersionInfo() {
	return QString() +
			"SimpleScreenRecorder " + SSR_VERSION + "\n"
#ifdef __clang__
			"Compiled with Clang " + QString::number(__clang_major__) + "." + QString::number(__clang_minor__) + "." + QString::number(__clang_patchlevel__) + "\n"
#else
			"Compiled with GCC " + QString::number(__GNUC__) + "." + QString::number(__GNUC_MINOR__) + "." + QString::number(__GNUC_PATCHLEVEL__) + "\n"
#endif
			"Qt: header " + QT_VERSION_STR + ", lib " + qVersion() + "\n"
			"libavformat: header " + av_version(LIBAVFORMAT_VERSION_INT) + ", lib " + av_version(avformat_version()) + "\n"
			"libavcodec: header " + av_version(LIBAVCODEC_VERSION_INT) + ", lib " + av_version(avcodec_version()) + "\n"
			"libavutil: header " + av_version(LIBAVUTIL_VERSION_INT) + ", lib " + av_version(avutil_version()) + "\n"
			"libswscale: header " + av_version(LIBSWSCALE_VERSION_INT) + ", lib " + av_version(swscale_version());
}

QString GetApplicationSystemDir(const QString& subdir) {
	QString dir = SSR_SYSTEM_DIR;
	if(!subdir.isEmpty())
		dir += "/" + subdir;
	return dir;
}

QString GetApplicationUserDir(const QString& subdir) {
	QString dir = QDir::homePath() + "/.ssr";
	if(!QDir(dir).exists()) {
		QString xdg_config_home = getenv("XDG_CONFIG_HOME");
		if(xdg_config_home.isEmpty())
			xdg_config_home = QDir::homePath() + "/.config";

		QString dir2 = xdg_config_home + "/simplescreenrecorder";
		if(QDir(dir2).exists())
			dir = dir2;
	}
	if(!subdir.isEmpty())
		dir += "/" + subdir;
	if(!QDir::root().mkpath(dir)) {
		Logger::LogError("[GetApplicationUserDir] " + Logger::tr("Error: Can't create configuration directory!"));
		throw 0;
	}
	return dir;
}
