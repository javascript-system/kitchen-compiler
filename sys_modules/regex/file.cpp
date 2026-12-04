namespace kc_sys_regex {

inline std::regex build(const kc::String& pattern) {
    try {
        return std::regex(pattern.data);
    } catch (const std::regex_error&) {
        kc::fatal("invalid regular expression '" + pattern.data + "'");
    }
}

bool matches(const kc::String& text, const kc::String& pattern) {
    return std::regex_match(text.data, build(pattern));
}

bool search(const kc::String& text, const kc::String& pattern) {
    return std::regex_search(text.data, build(pattern));
}

kc::String find(const kc::String& text, const kc::String& pattern) {
    std::smatch found;
    if (std::regex_search(text.data, found, build(pattern))) return kc::String(found.str());
    return kc::String();
}

long long indexOfMatch(const kc::String& text, const kc::String& pattern) {
    std::smatch found;
    if (std::regex_search(text.data, found, build(pattern))) return static_cast<long long>(found.position());
    return -1;
}

std::vector<kc::String> findAll(const kc::String& text, const kc::String& pattern) {
    std::vector<kc::String> result;
    std::regex expression = build(pattern);
    for (std::sregex_iterator it(text.data.begin(), text.data.end(), expression), stop; it != stop; ++it) {
        result.push_back(kc::String(it->str()));
    }
    return result;
}

long long count(const kc::String& text, const kc::String& pattern) {
    return static_cast<long long>(findAll(text, pattern).size());
}

std::vector<kc::String> groups(const kc::String& text, const kc::String& pattern) {
    std::vector<kc::String> result;
    std::smatch found;
    if (std::regex_search(text.data, found, build(pattern))) {
        for (std::size_t i = 1; i < found.size(); ++i) result.push_back(kc::String(found[i].str()));
    }
    return result;
}

kc::String replace(const kc::String& text, const kc::String& pattern, const kc::String& replacement) {
    return kc::String(std::regex_replace(text.data, build(pattern), replacement.data));
}

kc::String replaceFirst(const kc::String& text, const kc::String& pattern, const kc::String& replacement) {
    return kc::String(std::regex_replace(text.data, build(pattern), replacement.data,
                                         std::regex_constants::format_first_only));
}

std::vector<kc::String> split(const kc::String& text, const kc::String& pattern) {
    std::vector<kc::String> result;
    std::regex expression = build(pattern);
    std::sregex_token_iterator it(text.data.begin(), text.data.end(), expression, -1), stop;
    for (; it != stop; ++it) result.push_back(kc::String(it->str()));
    return result;
}

}  // namespace kc_sys_regex
