namespace kc_sys_bool {

kc::String toString(bool value) { return kc::String(value ? "true" : "false"); }

bool parse(const kc::String& text) {
    std::string lower = text.data;
    std::transform(lower.begin(), lower.end(), lower.begin(),
                   [](unsigned char c) { return static_cast<char>(std::tolower(c)); });
    if (lower == "true" || lower == "yes" || lower == "on" || lower == "1") return true;
    if (lower == "false" || lower == "no" || lower == "off" || lower == "0") return false;
    kc::fatal("cannot parse '" + text.data + "' as a boolean");
}

bool isBool(const kc::String& text) {
    std::string lower = text.data;
    std::transform(lower.begin(), lower.end(), lower.begin(),
                   [](unsigned char c) { return static_cast<char>(std::tolower(c)); });
    return lower == "true" || lower == "yes" || lower == "on" || lower == "1" ||
           lower == "false" || lower == "no" || lower == "off" || lower == "0";
}

long long toInt(bool value) { return value ? 1 : 0; }

bool exclusive(bool a, bool b) { return a != b; }

template <class V>
long long countTrue(const V& items) {
    long long total = 0;
    for (const auto& item : items) {
        if (item) ++total;
    }
    return total;
}

template <class V>
bool anyTrue(const V& items) {
    for (const auto& item : items) {
        if (item) return true;
    }
    return false;
}

template <class V>
bool allTrue(const V& items) {
    for (const auto& item : items) {
        if (!item) return false;
    }
    return true;
}

}  // namespace kc_sys_bool
