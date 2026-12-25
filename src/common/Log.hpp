#pragma once
#include "Core.hpp"

// Qt-free logging for the backend. Implemented in Logger.cpp while Qt remains.

// Marks text for translation (lupdate recognizes this name).
#ifndef QT_TRANSLATE_NOOP
#define QT_TRANSLATE_NOOP(context, text) text
#endif

namespace Log {
void Info(const std::string& str);
void Warning(const std::string& str);
void Error(const std::string& str);
std::string Translate(const char* context, const char* text);
}
