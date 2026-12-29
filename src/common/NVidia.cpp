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

#include "NVidia.hpp"
#include <cstdio>
#include <string>

// runs a fixed shell command, returns true if it exits successfully
static bool RunCommand(const char* command, std::string* output) {
	FILE *pipe = popen(command, "r");
	if(pipe == NULL)
		return false;
	char buffer[256];
	size_t num;
	while((num = fread(buffer, 1, sizeof(buffer), pipe)) != 0) {
		output->append(buffer, num);
	}
	return (pclose(pipe) == 0);
}

bool NVidiaGetFlipping() {
	std::string result;
	if(!RunCommand("nvidia-settings -tq AllowFlipping 2>/dev/null", &result))
		return false;
	size_t begin = result.find_first_not_of(" \t\r\n"), end = result.find_last_not_of(" \t\r\n");
	return (begin != std::string::npos && result.substr(begin, end - begin + 1) == "1");
}

bool NVidiaSetFlipping(bool enable) {
	std::string result;
	const char *command = (enable)? "nvidia-settings -a AllowFlipping=1 >/dev/null 2>&1" : "nvidia-settings -a AllowFlipping=0 >/dev/null 2>&1";
	if(!RunCommand(command, &result))
		return false;
	return (NVidiaGetFlipping() == enable);
}
