#include "OptionParser.hpp"

const char* const OPTION_HELP =
		"Usage: simplescreenrecorder [OPTIONS]\n"
		"\n"
		"Options:\n"
		"  --help                Show this help message.\n"
		"  --version             Show version information.\n"
		"  --settingsfile=FILE   Load and save program settings to FILE. If omitted,\n"
		"                        ~/.ssr/settings.conf is used.\n"
		"  --logfile[=FILE]      Write log messages to FILE. If FILE is omitted,\n"
		"                        ~/.ssr/log-DATE_TIME.txt is used.\n"
		"  --statsfile[=FILE]    Write recording statistics to FILE. If FILE is omitted,\n"
		"                        /dev/shm/simplescreenrecorder-stats-PID is used. It will\n"
		"                        be updated continuously and deleted when the recording\n"
		"                        page is closed.\n"
		"  --no-redirect-stderr  Don't redirect stderr to the log.\n"
		"  --no-systray          Don't show the system tray icon.\n"
		"  --start-hidden        Start the application in hidden form.\n"
		"  --start-recording     Start the recording immediately.\n"
		"  --activate-schedule   Activate the recording schedule immediately.\n"
		"  --syncdiagram         Show synchronization diagram (for debugging).\n"
		"  --benchmark           Run the internal benchmark.\n"
		"\n"
		"Commands accepted through stdin:\n"
		"  record-start          Start the recording.\n"
		"  record-pause          Pause the recording.\n"
		"  record-cancel         Cancel the recording and delete the output file.\n"
		"  record-save           Finish the recording and save the output file.\n"
		"  schedule-activate     Activate the recording schedule.\n"
		"  schedule-deactivate   Deactivate the recording schedule.\n"
		"  window-show           Show the application window.\n"
		"  window-hide           Hide the application window.\n"
		"  quit                  Quit the application.\n";

namespace {
enum class Value { NONE, OPTIONAL, REQUIRED };
struct Entry { const char *name; OptionId id; Value value; };
const Entry ENTRIES[] = {
	{"--help", OptionId::Help, Value::NONE},
	{"--version", OptionId::Version, Value::NONE},
	{"--settingsfile", OptionId::SettingsFile, Value::REQUIRED},
	{"--logfile", OptionId::LogFile, Value::OPTIONAL},
	{"--statsfile", OptionId::StatsFile, Value::OPTIONAL},
	{"--no-redirect-stderr", OptionId::NoRedirectStderr, Value::NONE},
	{"--no-systray", OptionId::NoSysTray, Value::NONE},
	{"--start-hidden", OptionId::StartHidden, Value::NONE},
	{"--start-recording", OptionId::StartRecording, Value::NONE},
	{"--activate-schedule", OptionId::ActivateSchedule, Value::NONE},
	{"--syncdiagram", OptionId::SyncDiagram, Value::NONE},
	{"--benchmark", OptionId::Benchmark, Value::NONE},
};
}

ParsedOption ParseOption(const std::string& arg) {
	ParsedOption result = {OptionId::Unknown, OptionError::Ok, arg, "", false};
	if(arg.empty() || arg[0] != '-') {
		result.error = OptionError::UnknownArgument;
		return result;
	}
	size_t p = arg.find('=');
	if(p != std::string::npos) {
		result.name = arg.substr(0, p);
		result.value = arg.substr(p + 1);
		result.has_value = true;
	}
	for(const Entry &entry : ENTRIES) {
		if(result.name != entry.name)
			continue;
		result.id = entry.id;
		if(entry.value == Value::REQUIRED && !result.has_value)
			result.error = OptionError::NeedsValue;
		if(entry.value == Value::NONE && result.has_value)
			result.error = OptionError::TakesNoValue;
		return result;
	}
	result.error = OptionError::UnknownOption;
	return result;
}
