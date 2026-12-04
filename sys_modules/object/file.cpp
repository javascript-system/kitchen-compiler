namespace kc_sys_object {

template <class O>
std::vector<kc::String> keys(const O&) {
    return O::keys();
}

template <class O>
long long length(const O&) {
    return static_cast<long long>(O::keys().size());
}

template <class O>
bool isEmpty(const O&) {
    return O::keys().empty();
}

template <class O, class K>
bool hasKey(const O&, const K& key) {
    for (const auto& name : O::keys()) {
        if (name == kc::to_str(key)) return true;
    }
    return false;
}

template <class O>
kc::String keyList(const O&, const kc::String& separator) {
    std::string result;
    bool first_item = true;
    for (const auto& name : O::keys()) {
        if (!first_item) result += separator.data;
        first_item = false;
        result += name.data;
    }
    return kc::String(result);
}

}  // namespace kc_sys_object
