#if defined(_WIN32)
#ifndef NOMINMAX
#define NOMINMAX
#endif
#include <windows.h>
#include <process.h>
#include <direct.h>
#else
#include <unistd.h>
#include <limits.h>
#include <sys/wait.h>
#include <sys/utsname.h>
#include <pwd.h>
#if defined(__APPLE__)
#include <mach-o/dyld.h>
#include <sys/sysctl.h>
#elif defined(__linux__)
#include <sys/sysinfo.h>
#endif
#endif

#if defined(_WIN32)
extern "C" char** _environ;
#else
extern char** environ;
#endif

namespace kc_sys_os {

#if defined(_WIN32)
#define KC_POPEN _popen
#define KC_PCLOSE _pclose
#else
#define KC_POPEN popen
#define KC_PCLOSE pclose
#endif

// ---- Ambiente --------------------------------------------------------------

kc::String env(const kc::String& name) {
    const char* value = std::getenv(name.data.c_str());
    return kc::String(value ? value : "");
}

kc::String envOr(const kc::String& name, const kc::String& fallback) {
    const char* value = std::getenv(name.data.c_str());
    return value ? kc::String(value) : fallback;
}

bool hasEnv(const kc::String& name) {
    return std::getenv(name.data.c_str()) != nullptr;
}

void setEnv(const kc::String& name, const kc::String& value) {
#if defined(_WIN32)
    if (_putenv_s(name.data.c_str(), value.data.c_str()) != 0)
        kc::fatal("cannot set the environment variable '" + name.data + "'");
#else
    if (setenv(name.data.c_str(), value.data.c_str(), 1) != 0)
        kc::fatal("cannot set the environment variable '" + name.data + "'");
#endif
}

void unsetEnv(const kc::String& name) {
#if defined(_WIN32)
    if (_putenv_s(name.data.c_str(), "") != 0)
        kc::fatal("cannot unset the environment variable '" + name.data + "'");
#else
    if (unsetenv(name.data.c_str()) != 0)
        kc::fatal("cannot unset the environment variable '" + name.data + "'");
#endif
}

std::vector<kc::String> envKeys() {
    std::vector<kc::String> keys;
#if defined(_WIN32)
    char** envp = _environ;
#else
    char** envp = environ;
#endif
    if (!envp) return keys;
    for (char** current = envp; *current != nullptr; ++current) {
        std::string entry(*current);
        std::size_t eq = entry.find('=');
        if (eq != std::string::npos && eq > 0) {
            keys.emplace_back(entry.substr(0, eq));
        }
    }
    return keys;
}

// ---- Sistema e Hardware ----------------------------------------------------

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

kc::String arch() {
#if defined(__x86_64__) || defined(_M_X64)
    return kc::String("x86_64");
#elif defined(__aarch64__) || defined(_M_ARM64)
    return kc::String("arm64");
#elif defined(__i386__) || defined(_M_IX86)
    return kc::String("x86");
#elif defined(__arm__) || defined(_M_ARM)
    return kc::String("arm");
#elif defined(__riscv)
    return kc::String("riscv");
#else
    return kc::String("unknown");
#endif
}

kc::String endianness() {
    const std::uint16_t probe = 0x0001;
    const auto* byte = reinterpret_cast<const std::uint8_t*>(&probe);
    return kc::String(*byte == 1 ? "little" : "big");
}

long long cpuCount() {
    unsigned int count = std::thread::hardware_concurrency();
    return count == 0 ? 1 : static_cast<long long>(count);
}

kc::String hostname() {
#if defined(_WIN32)
    char buf[MAX_COMPUTERNAME_LENGTH + 1];
    DWORD size = sizeof(buf);
    if (GetComputerNameA(buf, &size)) return kc::String(std::string(buf, size));
    return kc::String("unknown");
#else
    char buf[256];
    if (gethostname(buf, sizeof(buf)) == 0) {
        buf[sizeof(buf) - 1] = '\0';
        return kc::String(buf);
    }
    return kc::String("unknown");
#endif
}

kc::String username() {
#if defined(_WIN32)
    char buf[256];
    DWORD size = sizeof(buf);
    if (GetUserNameA(buf, &size) && size > 0) return kc::String(std::string(buf, size - 1));
    return env("USERNAME");
#else
    if (const char* user = std::getenv("USER")) return kc::String(user);
    if (struct passwd* pw = getpwuid(geteuid())) return kc::String(pw->pw_name);
    return kc::String("unknown");
#endif
}

long long uptimeMs() {
#if defined(_WIN32)
    return static_cast<long long>(GetTickCount64());
#elif defined(__linux__)
    struct sysinfo info {};
    if (sysinfo(&info) == 0) return static_cast<long long>(info.uptime) * 1000LL;
    return 0;
#elif defined(__APPLE__)
    struct timeval boottime {};
    std::size_t len = sizeof(boottime);
    int mib[2] = {CTL_KERN, KERN_BOOTTIME};
    if (sysctl(mib, 2, &boottime, &len, nullptr, 0) == 0) {
        auto now = std::chrono::system_clock::now().time_since_epoch();
        auto now_ms = std::chrono::duration_cast<std::chrono::milliseconds>(now).count();
        long long boot_ms = static_cast<long long>(boottime.tv_sec) * 1000LL + (boottime.tv_usec / 1000LL);
        return now_ms - boot_ms;
    }
    return 0;
#else
    return 0;
#endif
}

// ---- Diretórios e Caminhos -------------------------------------------------

kc::String cwd() {
    std::error_code ec;
    auto path = std::filesystem::current_path(ec);
    if (ec) kc::fatal("cannot determine current working directory: " + ec.message());
    return kc::String(path.string());
}

void chdir(const kc::String& path) {
    std::error_code ec;
    std::filesystem::current_path(std::filesystem::path(path.data), ec);
    if (ec) kc::fatal("cannot change directory to '" + path.data + "': " + ec.message());
}

kc::String homeDir() {
#if defined(_WIN32)
    if (const char* profile = std::getenv("USERPROFILE")) return kc::String(profile);
    const char* drive = std::getenv("HOMEDRIVE");
    const char* path = std::getenv("HOMEPATH");
    if (drive && path) return kc::String(std::string(drive) + std::string(path));
    return kc::String("");
#else
    if (const char* home = std::getenv("HOME")) return kc::String(home);
    if (struct passwd* pw = getpwuid(geteuid())) return kc::String(pw->pw_dir);
    return kc::String("");
#endif
}

kc::String tempDir() {
    std::error_code ec;
    auto path = std::filesystem::temp_directory_path(ec);
    if (ec) kc::fatal("cannot determine temporary directory: " + ec.message());
    return kc::String(path.string());
}

kc::String exePath() {
#if defined(_WIN32)
    char buf[MAX_PATH];
    DWORD len = GetModuleFileNameA(nullptr, buf, MAX_PATH);
    if (len == 0 || len == MAX_PATH) kc::fatal("cannot resolve executable path");
    return kc::String(std::string(buf, len));
#elif defined(__APPLE__)
    uint32_t size = 0;
    _NSGetExecutablePath(nullptr, &size);
    std::string buf(size, '\0');
    if (_NSGetExecutablePath(buf.data(), &size) != 0) kc::fatal("cannot resolve executable path");
    std::error_code ec;
    auto canonical = std::filesystem::weakly_canonical(buf.c_str(), ec);
    return kc::String(ec ? std::string(buf.c_str()) : canonical.string());
#elif defined(__linux__)
    std::error_code ec;
    auto path = std::filesystem::read_symlink("/proc/self/exe", ec);
    if (ec) kc::fatal("cannot resolve executable path: " + ec.message());
    return kc::String(path.string());
#else
    return kc::String("");
#endif
}

kc::String pathSep() {
    return kc::String(std::string(1, static_cast<char>(std::filesystem::path::preferred_separator)));
}

kc::String pathJoin(const kc::String& base, const kc::String& child) {
    std::filesystem::path joined = std::filesystem::path(base.data) / std::filesystem::path(child.data);
    return kc::String(joined.string());
}

kc::String pathNormalize(const kc::String& path) {
    return kc::String(std::filesystem::path(path.data).lexically_normal().string());
}

// ---- Processos e Execução --------------------------------------------------

long long pid() {
#if defined(_WIN32)
    return static_cast<long long>(_getpid());
#else
    return static_cast<long long>(getpid());
#endif
}

long long ppid() {
#if defined(_WIN32)
    return 0;  // Windows não expõe ppid sem snapshot de Toolhelp32
#else
    return static_cast<long long>(getppid());
#endif
}

kc::String which(const kc::String& binary) {
    if (binary.data.empty()) return kc::String("");
    std::filesystem::path target(binary.data);
    if (target.has_parent_path()) {
        std::error_code ec;
        if (std::filesystem::is_regular_file(target, ec)) {
            return kc::String(std::filesystem::weakly_canonical(target, ec).string());
        }
        return kc::String("");
    }

    const char* raw_path = std::getenv("PATH");
    if (!raw_path) return kc::String("");

#if defined(_WIN32)
    const char sep = ';';
    std::vector<std::string> exts = {"", ".exe", ".cmd", ".bat", ".com"};
#else
    const char sep = ':';
    std::vector<std::string> exts = {""};
#endif

    std::stringstream ss(raw_path);
    std::string dir;
    while (std::getline(ss, dir, sep)) {
        if (dir.empty()) continue;
        for (const auto& ext : exts) {
            std::filesystem::path candidate = std::filesystem::path(dir) / (binary.data + ext);
            std::error_code ec;
            if (!std::filesystem::is_regular_file(candidate, ec)) continue;
#if !defined(_WIN32)
            if (access(candidate.c_str(), X_OK) != 0) continue;
#endif
            return kc::String(candidate.string());
        }
    }
    return kc::String("");
}

long long run(const kc::String& command) {
    std::cout.flush();
    int status = std::system(command.data.c_str());
    if (status == -1) return -1;
#if !defined(_WIN32)
    if (WIFEXITED(status)) return static_cast<long long>(WEXITSTATUS(status));
    if (WIFSIGNALED(status)) return static_cast<long long>(128 + WTERMSIG(status));
#endif
    return static_cast<long long>(status);
}

kc::String capture(const kc::String& command) {
    std::cout.flush();
    FILE* pipe = KC_POPEN(command.data.c_str(), "r");
    if (!pipe) kc::fatal("cannot run '" + command.data + "'");
    std::string output;
    char buffer[4096];
    while (std::size_t got = std::fread(buffer, 1, sizeof(buffer), pipe)) {
        output.append(buffer, got);
    }
    KC_PCLOSE(pipe);
    return kc::String(output);
}

void quit(long long code) {
    kc::terminate(static_cast<int>(code));
}

}  // namespace kc_sys_os
