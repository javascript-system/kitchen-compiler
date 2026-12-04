namespace kc_sys_string {

inline bool is_blank_char(char c) {
    return c == ' ' || c == '\t' || c == '\r' || c == '\n' || c == '\v' || c == '\f';
}

kc::String itoa(long long value) {
    return kc::String(std::to_string(value));
}

kc::String ftoa(double value) {
    return kc::to_str(value);
}

long long parseInt(const kc::String& text) {
    try {
        return std::stoll(text.data);
    } catch (...) {
        kc::fatal("cannot parse '" + text.data + "' as an integer");
    }
}

double parseFloat(const kc::String& text) {
    try {
        return std::stod(text.data);
    } catch (...) {
        kc::fatal("cannot parse '" + text.data + "' as a number");
    }
}

bool isInt(const kc::String& text) {
    try {
        std::size_t used = 0;
        std::stoll(text.data, &used);
        return used == text.data.size();
    } catch (...) {
        return false;
    }
}

bool isFloat(const kc::String& text) {
    try {
        std::size_t used = 0;
        std::stod(text.data, &used);
        return used == text.data.size();
    } catch (...) {
        return false;
    }
}

kc::String toUpper(const kc::String& text) {
    std::string result = text.data;
    std::transform(result.begin(), result.end(), result.begin(),
                   [](unsigned char c) { return static_cast<char>(std::toupper(c)); });
    return kc::String(result);
}

kc::String toLower(const kc::String& text) {
    std::string result = text.data;
    std::transform(result.begin(), result.end(), result.begin(),
                   [](unsigned char c) { return static_cast<char>(std::tolower(c)); });
    return kc::String(result);
}

kc::String capitalize(const kc::String& text) {
    std::string result = text.data;
    bool start = true;
    for (auto& c : result) {
        if (is_blank_char(c)) {
            start = true;
        } else if (start) {
            c = static_cast<char>(std::toupper(static_cast<unsigned char>(c)));
            start = false;
        } else {
            c = static_cast<char>(std::tolower(static_cast<unsigned char>(c)));
        }
    }
    return kc::String(result);
}

long long length(const kc::String& text) {
    return static_cast<long long>(text.data.size());
}

bool isEmpty(const kc::String& text) {
    return text.data.empty();
}

bool isBlank(const kc::String& text) {
    for (char c : text.data) {
        if (!is_blank_char(c)) return false;
    }
    return true;
}

kc::String trim(const kc::String& text) {
    const std::string blanks = " \t\r\n";
    std::size_t first = text.data.find_first_not_of(blanks);
    if (first == std::string::npos) return kc::String();
    std::size_t last = text.data.find_last_not_of(blanks);
    return kc::String(text.data.substr(first, last - first + 1));
}

kc::String trimStart(const kc::String& text) {
    std::size_t first = text.data.find_first_not_of(" \t\r\n");
    if (first == std::string::npos) return kc::String();
    return kc::String(text.data.substr(first));
}

kc::String trimEnd(const kc::String& text) {
    std::size_t last = text.data.find_last_not_of(" \t\r\n");
    if (last == std::string::npos) return kc::String();
    return kc::String(text.data.substr(0, last + 1));
}

bool contains(const kc::String& text, const kc::String& part) {
    return text.data.find(part.data) != std::string::npos;
}

bool startsWith(const kc::String& text, const kc::String& part) {
    if (part.data.size() > text.data.size()) return false;
    return text.data.compare(0, part.data.size(), part.data) == 0;
}

bool endsWith(const kc::String& text, const kc::String& part) {
    if (part.data.size() > text.data.size()) return false;
    return text.data.compare(text.data.size() - part.data.size(), part.data.size(), part.data) == 0;
}

long long indexOf(const kc::String& text, const kc::String& part) {
    std::size_t found = text.data.find(part.data);
    return found == std::string::npos ? -1 : static_cast<long long>(found);
}

long long lastIndexOf(const kc::String& text, const kc::String& part) {
    std::size_t found = text.data.rfind(part.data);
    return found == std::string::npos ? -1 : static_cast<long long>(found);
}

long long count(const kc::String& text, const kc::String& part) {
    if (part.data.empty()) return 0;
    long long total = 0;
    std::size_t position = 0;
    while ((position = text.data.find(part.data, position)) != std::string::npos) {
        ++total;
        position += part.data.size();
    }
    return total;
}

kc::String replace(const kc::String& text, const kc::String& from, const kc::String& to) {
    if (from.data.empty()) return text;
    std::string result;
    std::size_t position = 0;
    while (true) {
        std::size_t found = text.data.find(from.data, position);
        if (found == std::string::npos) break;
        result.append(text.data, position, found - position);
        result += to.data;
        position = found + from.data.size();
    }
    result.append(text.data, position, std::string::npos);
    return kc::String(result);
}

kc::String replaceFirst(const kc::String& text, const kc::String& from, const kc::String& to) {
    if (from.data.empty()) return text;
    std::size_t found = text.data.find(from.data);
    if (found == std::string::npos) return text;
    std::string result = text.data;
    result.replace(found, from.data.size(), to.data);
    return kc::String(result);
}

kc::String removePrefix(const kc::String& text, const kc::String& part) {
    if (startsWith(text, part)) return kc::String(text.data.substr(part.data.size()));
    return text;
}

kc::String removeSuffix(const kc::String& text, const kc::String& part) {
    if (endsWith(text, part)) return kc::String(text.data.substr(0, text.data.size() - part.data.size()));
    return text;
}

kc::String substr(const kc::String& text, long long start, long long count) {
    long long size = static_cast<long long>(text.data.size());
    if (start < 0 || start > size) kc::fatal("substr start is out of range");
    if (count < 0 || start + count > size) count = size - start;
    return kc::String(text.data.substr(static_cast<std::size_t>(start), static_cast<std::size_t>(count)));
}

kc::String left(const kc::String& text, long long amount) {
    if (amount < 0) kc::fatal("left needs a non-negative amount");
    return kc::String(text.data.substr(0, static_cast<std::size_t>(amount)));
}

kc::String right(const kc::String& text, long long amount) {
    if (amount < 0) kc::fatal("right needs a non-negative amount");
    std::size_t size = text.data.size();
    std::size_t take = std::min(size, static_cast<std::size_t>(amount));
    return kc::String(text.data.substr(size - take));
}

char charAt(const kc::String& text, long long index) {
    if (index < 0 || index >= static_cast<long long>(text.data.size())) kc::fatal("charAt index is out of range");
    return text.data[static_cast<std::size_t>(index)];
}

kc::String times(const kc::String& text, long long amount) {
    std::string result;
    for (long long i = 0; i < amount; ++i) result += text.data;
    return kc::String(result);
}

kc::String padLeft(const kc::String& text, long long width, const kc::String& filler) {
    if (filler.data.empty()) kc::fatal("padLeft needs a non-empty filler");
    std::string pad;
    while (static_cast<long long>(pad.size() + text.data.size()) < width) pad += filler.data;
    pad.resize(static_cast<std::size_t>(std::max<long long>(0, width - static_cast<long long>(text.data.size()))));
    return kc::String(pad + text.data);
}

kc::String padRight(const kc::String& text, long long width, const kc::String& filler) {
    if (filler.data.empty()) kc::fatal("padRight needs a non-empty filler");
    std::string pad;
    while (static_cast<long long>(pad.size() + text.data.size()) < width) pad += filler.data;
    pad.resize(static_cast<std::size_t>(std::max<long long>(0, width - static_cast<long long>(text.data.size()))));
    return kc::String(text.data + pad);
}

kc::String center(const kc::String& text, long long width, const kc::String& filler) {
    if (filler.data.empty()) kc::fatal("center needs a non-empty filler");
    long long size = static_cast<long long>(text.data.size());
    if (width <= size) return text;
    long long total = width - size;
    long long before = total / 2;
    std::string left_pad, right_pad;
    while (static_cast<long long>(left_pad.size()) < before) left_pad += filler.data;
    left_pad.resize(static_cast<std::size_t>(before));
    while (static_cast<long long>(right_pad.size()) < total - before) right_pad += filler.data;
    right_pad.resize(static_cast<std::size_t>(total - before));
    return kc::String(left_pad + text.data + right_pad);
}

kc::String truncate(const kc::String& text, long long width, const kc::String& marker) {
    long long size = static_cast<long long>(text.data.size());
    if (width < 0) kc::fatal("truncate needs a non-negative width");
    if (size <= width) return text;
    long long keep = width - static_cast<long long>(marker.data.size());
    if (keep < 0) keep = 0;
    return kc::String(text.data.substr(0, static_cast<std::size_t>(keep)) + marker.data);
}

std::vector<kc::String> split(const kc::String& text, const kc::String& separator) {
    std::vector<kc::String> parts;
    if (separator.data.empty()) {
        for (char c : text.data) parts.push_back(kc::String(std::string(1, c)));
        return parts;
    }
    std::size_t position = 0;
    while (true) {
        std::size_t found = text.data.find(separator.data, position);
        if (found == std::string::npos) break;
        parts.push_back(kc::String(text.data.substr(position, found - position)));
        position = found + separator.data.size();
    }
    parts.push_back(kc::String(text.data.substr(position)));
    return parts;
}

std::vector<kc::String> words(const kc::String& text) {
    std::vector<kc::String> parts;
    std::string current;
    for (char c : text.data) {
        if (is_blank_char(c)) {
            if (!current.empty()) parts.push_back(kc::String(current));
            current.clear();
        } else {
            current += c;
        }
    }
    if (!current.empty()) parts.push_back(kc::String(current));
    return parts;
}

std::vector<kc::String> splitLines(const kc::String& text) {
    std::vector<kc::String> parts;
    std::string current;
    for (std::size_t i = 0; i < text.data.size(); ++i) {
        char c = text.data[i];
        if (c == '\r') {
            if (i + 1 < text.data.size() && text.data[i + 1] == '\n') ++i;
            parts.push_back(kc::String(current));
            current.clear();
        } else if (c == '\n') {
            parts.push_back(kc::String(current));
            current.clear();
        } else {
            current += c;
        }
    }
    if (!current.empty()) parts.push_back(kc::String(current));
    return parts;
}

std::vector<char> chars(const kc::String& text) {
    return std::vector<char>(text.data.begin(), text.data.end());
}

template <class V>
kc::String fromChars(const V& items) {
    std::string result;
    for (const auto& item : items) result += static_cast<char>(item);
    return kc::String(result);
}

kc::String reverse(const kc::String& text) {
    std::string result(text.data.rbegin(), text.data.rend());
    return kc::String(result);
}

bool isPalindrome(const kc::String& text) {
    std::size_t i = 0;
    std::size_t j = text.data.size();
    while (i + 1 < j) {
        if (text.data[i] != text.data[j - 1]) return false;
        ++i;
        --j;
    }
    return true;
}

bool equalsIgnoreCase(const kc::String& a, const kc::String& b) {
    if (a.data.size() != b.data.size()) return false;
    for (std::size_t i = 0; i < a.data.size(); ++i) {
        if (std::tolower(static_cast<unsigned char>(a.data[i])) !=
            std::tolower(static_cast<unsigned char>(b.data[i]))) return false;
    }
    return true;
}

long long compare(const kc::String& a, const kc::String& b) {
    int result = a.data.compare(b.data);
    return result < 0 ? -1 : (result > 0 ? 1 : 0);
}

}  // namespace kc_sys_string
