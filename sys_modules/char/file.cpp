namespace kc_sys_char {

inline int code(char c) { return static_cast<unsigned char>(c); }

bool isDigit(char c) { return std::isdigit(code(c)) != 0; }
bool isAlpha(char c) { return std::isalpha(code(c)) != 0; }
bool isAlnum(char c) { return std::isalnum(code(c)) != 0; }
bool isUpper(char c) { return std::isupper(code(c)) != 0; }
bool isLower(char c) { return std::islower(code(c)) != 0; }
bool isSpace(char c) { return std::isspace(code(c)) != 0; }
bool isPunct(char c) { return std::ispunct(code(c)) != 0; }
bool isHexDigit(char c) { return std::isxdigit(code(c)) != 0; }

char toUpper(char c) { return static_cast<char>(std::toupper(code(c))); }
char toLower(char c) { return static_cast<char>(std::tolower(code(c))); }

long long toInt(char c) { return code(c); }

char fromInt(long long value) {
    if (value < 0 || value > 255) kc::fatal("fromInt needs a value between 0 and 255");
    return static_cast<char>(value);
}

kc::String toString(char c) { return kc::String(std::string(1, c)); }

long long digitValue(char c) {
    if (c >= '0' && c <= '9') return c - '0';
    if (c >= 'a' && c <= 'z') return c - 'a' + 10;
    if (c >= 'A' && c <= 'Z') return c - 'A' + 10;
    return -1;
}

char fromDigit(long long value) {
    if (value < 0 || value > 35) kc::fatal("fromDigit needs a value between 0 and 35");
    return value < 10 ? static_cast<char>('0' + value) : static_cast<char>('a' + (value - 10));
}

}  // namespace kc_sys_char
