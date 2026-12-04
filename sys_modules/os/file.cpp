namespace kc_sys_os {

#if defined(_WIN32)
#define KC_POPEN _popen
#define KC_PCLOSE _pclose
#else
#define KC_POPEN popen
#define KC_PCLOSE pclose
#endif

kc::String env(const kc::String& name) {
    const char* value = std::getenv(name.data.c_str());
    return kc::String(value ? value : "");
}

bool hasEnv(const kc::String& name) {
    return std::getenv(name.data.c_str()) != nullptr;
}

void setEnv(const kc::String& name, const kc::String& value) {
#if defined(_WIN32)
    if (_putenv_s(name.data.c_str(), value.data.c_str()) != 0) kc::fatal("cannot set the environment variable '" + name.data + "'");
#else
    if (setenv(name.data.c_str(), value.data.c_str(), 1) != 0) kc::fatal("cannot set the environment variable '" + name.data + "'");
#endif
}

kc::String platform() {
#if defined(_WIN32)
    return kc::String("windows");
#elif defined(__APPLE__)
    return kc::String("macos");
#elif defined(__linux__)
    return kc::String("linux");
#else
    return kc::String("unknown");
#endif
}

long long cpuCount() {
    unsigned int count = std::thread::hardware_concurrency();
    return count == 0 ? 1 : static_cast<long long>(count);
}

long long run(const kc::String& command) {
    std::cout.flush();
    int status = std::system(command.data.c_str());
    return static_cast<long long>(status);
}

kc::String capture(const kc::String& command) {
    std::cout.flush();
    FILE* pipe = KC_POPEN(command.data.c_str(), "r");
    if (!pipe) kc::fatal("cannot run '" + command.data + "'");
    std::string output;
    char buffer[4096];
    while (std::size_t got = std::fread(buffer, 1, sizeof(buffer), pipe)) output.append(buffer, got);
    KC_PCLOSE(pipe);
    return kc::String(output);
}

}  // namespace kc_sys_os
