#pragma once
#include <string>

// Qt-free parsing of a single command-line argument.

enum class OptionId {
	Help, Version, SettingsFile, LogFile, StatsFile, NoRedirectStderr, NoSysTray,
	StartHidden, StartRecording, ActivateSchedule, SyncDiagram, Benchmark, Unknown
};

enum class OptionError { Ok, UnknownOption, UnknownArgument, NeedsValue, TakesNoValue };

struct ParsedOption {
	OptionId id;
	OptionError error;
	std::string name, value;
	bool has_value;
};

ParsedOption ParseOption(const std::string& arg);
extern const char* const OPTION_HELP;
