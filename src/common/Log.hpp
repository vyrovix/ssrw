#pragma once
#include "Core.hpp"
#include <sstream>

// Qt-free logging for the backend. Implemented in Logger.cpp while Qt remains.

// Marks text for translation (lupdate recognizes this name).
#ifndef QT_TRANSLATE_NOOP
#define QT_TRANSLATE_NOOP(context, text) text
#endif

namespace Log {
void Info(const std::string& str);
void Warning(const std::string& str);
void Error(const std::string& str);
std::string Translate(const char* context, const char* text, const char* comment = nullptr);

template<typename T>
std::string Str(const T& value) {
	std::ostringstream stream;
	stream.imbue(std::locale::classic());
	stream << value;
	return stream.str();
}

template<typename T>
std::string Hex(const T& value) {
	std::ostringstream stream;
	stream << std::hex << value;
	return stream.str();
}

// like Str, right-aligned in a field of the given width
template<typename T>
std::string Pad(const T& value, size_t width) {
	std::string result = Str(value);
	if(result.size() < width)
		result.insert(0, width - result.size(), ' ');
	return result;
}

// replaces %1, %2, ... with the arguments
inline std::string Format(const std::string& text, std::initializer_list<std::string> args) {
	std::string result;
	for(size_t i = 0; i < text.size(); ++i) {
		size_t n = (text[i] == '%' && i + 1 < text.size())? (size_t) (text[i + 1] - '1') : args.size();
		if(n < args.size()) {
			result += args.begin()[n];
			++i;
		} else {
			result += text[i];
		}
	}
	return result;
}
}
