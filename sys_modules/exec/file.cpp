#if defined(_WIN32)
#error "the exec module is not supported on Windows yet (it needs POSIX fork/exec)"
#else
#include <fcntl.h>
#include <limits.h>
#include <poll.h>
#include <signal.h>
#include <sys/stat.h>
#include <sys/types.h>
#include <sys/wait.h>
#include <unistd.h>
extern char** environ;
#endif

namespace kc_sys_exec {

// Error model: problems with the outside world (command not found, process died,
// timeout) never stop the program. The call returns -1 / false / "" and
// lastError() says why. Programming mistakes (unknown handle, negative size) stop
// the program with a runtime error, like an out-of-range index does.

enum : long long {
    FLAG_PIPE_IN = 1,
    FLAG_PIPE_OUT = 2,
    FLAG_PIPE_ERR = 4,
    FLAG_MERGE_ERR = 8,
    FLAG_CLEAN_ENV = 16,
    FLAG_DETACH = 32,
    FLAG_SILENCE_OUT = 64,
    FLAG_SILENCE_ERR = 128,
};

static std::string g_error;

static void setError(const std::string& message) { g_error = message; }
static void setErrno(const std::string& what) { g_error = what + ": " + std::strerror(errno); }

kc::String lastError() { return kc::String(g_error); }
void clearError() { g_error.clear(); }

long long flagPipeIn() { return FLAG_PIPE_IN; }
long long flagPipeOut() { return FLAG_PIPE_OUT; }
long long flagPipeErr() { return FLAG_PIPE_ERR; }
long long flagMergeErr() { return FLAG_MERGE_ERR; }
long long flagCleanEnv() { return FLAG_CLEAN_ENV; }
long long flagDetach() { return FLAG_DETACH; }
long long flagSilenceOut() { return FLAG_SILENCE_OUT; }
long long flagSilenceErr() { return FLAG_SILENCE_ERR; }

// ---- low level helpers ---------------------------------------------------------

static void ignoreSigpipe() {
    static bool done = false;
    if (!done) {
        done = true;
        // Writing to a process that already exited must return an error, not kill us.
        // Children get the default disposition back before exec.
        ::signal(SIGPIPE, SIG_IGN);
    }
}

static void closeFd(int& fd) {
    if (fd >= 0) {
        ::close(fd);
        fd = -1;
    }
}

static void setCloexec(int fd) {
    int flags = ::fcntl(fd, F_GETFD);
    if (flags >= 0) ::fcntl(fd, F_SETFD, flags | FD_CLOEXEC);
}

static void setNonBlocking(int fd) {
    int flags = ::fcntl(fd, F_GETFL);
    if (flags >= 0) ::fcntl(fd, F_SETFL, flags | O_NONBLOCK);
}

static bool makePipe(int fds[2]) {
    if (::pipe(fds) != 0) return false;
    setCloexec(fds[0]);
    setCloexec(fds[1]);
    return true;
}

static long long nowMs() {
    return std::chrono::duration_cast<std::chrono::milliseconds>(
               std::chrono::steady_clock::now().time_since_epoch()).count();
}

static void sleepShort() { std::this_thread::sleep_for(std::chrono::milliseconds(2)); }

static bool executableFile(const std::string& path) {
    struct stat info;
    if (::stat(path.c_str(), &info) != 0) return false;
    return S_ISREG(info.st_mode) && ::access(path.c_str(), X_OK) == 0;
}

static std::string currentDir() {
    char buffer[PATH_MAX];
    if (::getcwd(buffer, sizeof buffer)) return buffer;
    return ".";
}

// Finds the program like the shell does. Returns "" when it does not exist.
static std::string resolveExecutable(const std::string& command) {
    if (command.empty()) return "";
    if (command.find('/') != std::string::npos) {
        std::string path = command[0] == '/' ? command : currentDir() + "/" + command;
        return executableFile(path) ? path : "";
    }
    const char* raw = std::getenv("PATH");
    std::string paths = raw ? raw : "/usr/local/bin:/usr/bin:/bin";
    std::size_t start = 0;
    while (start <= paths.size()) {
        std::size_t end = paths.find(':', start);
        if (end == std::string::npos) end = paths.size();
        std::string dir = paths.substr(start, end - start);
        if (dir.empty()) dir = ".";
        std::string candidate = dir + "/" + command;
        if (executableFile(candidate)) {
            if (candidate[0] != '/') candidate = currentDir() + "/" + candidate;
            return candidate;
        }
        start = end + 1;
    }
    return "";
}

// ---- process table ---------------------------------------------------------------

struct Proc {
    pid_t pid = -1;
    int in = -1;
    int out = -1;
    int err = -1;
    bool done = false;
    int code = -1;
    int sig = 0;
    bool outEof = false;
    bool errEof = false;
    std::string outBuf;
    std::string errBuf;
};

static std::map<long long, Proc> g_procs;
static long long g_nextProc = 1;

static Proc& procFor(long long handle) {
    auto found = g_procs.find(handle);
    if (found == g_procs.end()) kc::fatal("invalid process handle " + std::to_string(handle));
    return found->second;
}

static bool reap(Proc& p, bool block) {
    if (p.done) return true;
    if (p.pid <= 0) return true;
    int status = 0;
    while (true) {
        pid_t r = ::waitpid(p.pid, &status, block ? 0 : WNOHANG);
        if (r == p.pid) break;
        if (r == 0) return false;
        if (r < 0 && errno == EINTR) continue;
        // ECHILD: somebody else collected it. Treat as finished with unknown status.
        p.done = true;
        p.code = -1;
        return true;
    }
    p.done = true;
    if (WIFEXITED(status)) {
        p.code = WEXITSTATUS(status);
    } else if (WIFSIGNALED(status)) {
        p.sig = WTERMSIG(status);
        p.code = 128 + p.sig;
    }
    return true;
}

static bool waitDeadline(Proc& p, long long timeoutMs) {
    long long deadline = nowMs() + timeoutMs;
    while (!reap(p, false)) {
        if (timeoutMs >= 0 && nowMs() >= deadline) return false;
        sleepShort();
    }
    return true;
}

static void applyEnv(std::vector<std::string>& env, const std::string& entry) {
    std::size_t eq = entry.find('=');
    if (eq == std::string::npos || eq == 0) return;
    std::string key = entry.substr(0, eq + 1);
    for (std::string& existing : env) {
        if (existing.compare(0, key.size(), key) == 0) {
            existing = entry;
            return;
        }
    }
    env.push_back(entry);
}

static bool launch(const std::string& command, const std::vector<std::string>& args, const std::string& cwd,
                   const std::vector<std::string>& envOverrides, long long flags, Proc& proc) {
    ignoreSigpipe();
    std::string exe = resolveExecutable(command);
    if (exe.empty()) {
        setError("cannot execute '" + command + "': command not found or not executable");
        return false;
    }
    std::vector<std::string> argvStore;
    argvStore.push_back(command);
    for (const std::string& a : args) argvStore.push_back(a);
    std::vector<char*> argvPtrs;
    for (std::string& a : argvStore) argvPtrs.push_back(&a[0]);
    argvPtrs.push_back(nullptr);

    std::vector<std::string> envStore;
    if (!(flags & FLAG_CLEAN_ENV)) {
        for (char** e = environ; e && *e; ++e) envStore.push_back(*e);
    }
    for (const std::string& entry : envOverrides) applyEnv(envStore, entry);
    std::vector<char*> envPtrs;
    for (std::string& e : envStore) envPtrs.push_back(&e[0]);
    envPtrs.push_back(nullptr);

    bool pipeIn = flags & FLAG_PIPE_IN;
    bool pipeOut = flags & FLAG_PIPE_OUT;
    bool pipeErr = (flags & FLAG_PIPE_ERR) && !(flags & FLAG_MERGE_ERR);
    bool mergeErr = flags & FLAG_MERGE_ERR;
    bool detach = flags & FLAG_DETACH;
    bool nullOut = (flags & FLAG_SILENCE_OUT) || (detach && !pipeOut);
    bool nullErr = (flags & FLAG_SILENCE_ERR) || (detach && !pipeErr && !mergeErr);

    int inPipe[2] = {-1, -1}, outPipe[2] = {-1, -1}, errPipe[2] = {-1, -1}, statusPipe[2] = {-1, -1};
    auto cleanup = [&]() {
        for (int* p : {inPipe, outPipe, errPipe, statusPipe}) {
            closeFd(p[0]);
            closeFd(p[1]);
        }
    };
    if ((pipeIn && !makePipe(inPipe)) || (pipeOut && !makePipe(outPipe)) || (pipeErr && !makePipe(errPipe)) ||
        !makePipe(statusPipe)) {
        setErrno("cannot create pipes");
        cleanup();
        return false;
    }

    std::cout.flush();
    std::cerr.flush();
    pid_t pid = ::fork();
    if (pid < 0) {
        setErrno("fork failed");
        cleanup();
        return false;
    }
    if (pid == 0) {
        // Child: only async-signal-safe calls from here on.
        ::signal(SIGPIPE, SIG_DFL);
        if (detach) ::setsid();
        if (!cwd.empty() && ::chdir(cwd.c_str()) != 0) {
            int e = errno;
            ssize_t ignored = ::write(statusPipe[1], &e, sizeof e);
            (void)ignored;
            ::_exit(127);
        }
        if (pipeIn) {
            ::dup2(inPipe[0], 0);
        } else if (detach) {
            int fd = ::open("/dev/null", O_RDONLY);
            if (fd >= 0) ::dup2(fd, 0);
        }
        if (pipeOut) {
            ::dup2(outPipe[1], 1);
        } else if (nullOut) {
            int fd = ::open("/dev/null", O_WRONLY);
            if (fd >= 0) ::dup2(fd, 1);
        }
        if (pipeErr) {
            ::dup2(errPipe[1], 2);
        } else if (mergeErr) {
            ::dup2(1, 2);
        } else if (nullErr) {
            int fd = ::open("/dev/null", O_WRONLY);
            if (fd >= 0) ::dup2(fd, 2);
        }
        ::execve(exe.c_str(), argvPtrs.data(), envPtrs.data());
        int e = errno;
        ssize_t ignored = ::write(statusPipe[1], &e, sizeof e);
        (void)ignored;
        ::_exit(127);
    }

    closeFd(inPipe[0]);
    closeFd(outPipe[1]);
    closeFd(errPipe[1]);
    closeFd(statusPipe[1]);
    int childErrno = 0;
    ssize_t got;
    do {
        got = ::read(statusPipe[0], &childErrno, sizeof childErrno);
    } while (got < 0 && errno == EINTR);
    closeFd(statusPipe[0]);
    if (got == static_cast<ssize_t>(sizeof childErrno)) {
        int status = 0;
        ::waitpid(pid, &status, 0);
        errno = childErrno;
        setErrno("cannot execute '" + command + "'");
        closeFd(inPipe[1]);
        closeFd(outPipe[0]);
        closeFd(errPipe[0]);
        return false;
    }
    proc = Proc();
    proc.pid = pid;
    proc.in = inPipe[1];
    proc.out = outPipe[0];
    proc.err = errPipe[0];
    proc.outEof = proc.out < 0;
    proc.errEof = proc.err < 0;
    return true;
}

static std::vector<std::string> plain(const std::vector<kc::String>& items) {
    std::vector<std::string> out;
    for (const kc::String& s : items) out.push_back(s.data);
    return out;
}

static long long registerProc(Proc&& proc) {
    long long id = g_nextProc++;
    g_procs[id] = std::move(proc);
    return id;
}

// ---- run to completion ------------------------------------------------------------

static long long exitStatusOf(Proc& p) {
    return p.code;
}

long long run(const kc::String& command, const std::vector<kc::String>& args) {
    Proc p;
    if (!launch(command.data, plain(args), "", {}, 0, p)) return -1;
    reap(p, true);
    clearError();
    return exitStatusOf(p);
}

long long runIn(const kc::String& command, const std::vector<kc::String>& args, const kc::String& cwd,
                const std::vector<kc::String>& env) {
    Proc p;
    if (!launch(command.data, plain(args), cwd.data, plain(env), 0, p)) return -1;
    reap(p, true);
    clearError();
    return exitStatusOf(p);
}

long long shell(const kc::String& commandLine) {
    Proc p;
    if (!launch("/bin/sh", {"-c", commandLine.data}, "", {}, 0, p)) return -1;
    reap(p, true);
    clearError();
    return exitStatusOf(p);
}

// ---- capture ---------------------------------------------------------------------

struct Result {
    std::string out;
    std::string err;
    long long code = -1;
    long long sig = 0;
    bool timedOut = false;
};

static std::map<long long, Result> g_results;
static long long g_nextResult = 1;

static void stopHard(Proc& p, long long graceMs) {
    if (reap(p, false)) return;
    ::kill(p.pid, SIGTERM);
    if (waitDeadline(p, graceMs)) return;
    ::kill(p.pid, SIGKILL);
    reap(p, true);
}

static long long captureImpl(const std::string& command, const std::vector<std::string>& args, const std::string& cwd,
                             const std::vector<std::string>& env, const std::string& input, long long timeoutMs,
                             bool mergeErr) {
    long long flags = FLAG_PIPE_IN | FLAG_PIPE_OUT | (mergeErr ? FLAG_MERGE_ERR : FLAG_PIPE_ERR);
    Proc p;
    if (!launch(command, args, cwd, env, flags, p)) return -1;
    setNonBlocking(p.in);
    setNonBlocking(p.out);
    if (p.err >= 0) setNonBlocking(p.err);
    Result result;
    std::size_t written = 0;
    if (input.empty()) closeFd(p.in);
    long long deadline = timeoutMs > 0 ? nowMs() + timeoutMs : -1;  // 0 = no limit
    char chunk[16384];
    while (p.in >= 0 || p.out >= 0 || p.err >= 0) {
        struct pollfd fds[3];
        int count = 0;
        int kinds[3];
        if (p.in >= 0) { fds[count] = {p.in, POLLOUT, 0}; kinds[count++] = 0; }
        if (p.out >= 0) { fds[count] = {p.out, POLLIN, 0}; kinds[count++] = 1; }
        if (p.err >= 0) { fds[count] = {p.err, POLLIN, 0}; kinds[count++] = 2; }
        int wait = 100;
        if (deadline >= 0) {
            long long left = deadline - nowMs();
            if (left <= 0) {
                result.timedOut = true;
                break;
            }
            if (left < wait) wait = static_cast<int>(left);
        }
        int ready = ::poll(fds, count, wait);
        if (ready < 0 && errno != EINTR) break;
        for (int i = 0; i < count; ++i) {
            if (!fds[i].revents) continue;
            if (kinds[i] == 0) {
                ssize_t n = ::write(p.in, input.data() + written, input.size() - written);
                if (n > 0) written += static_cast<std::size_t>(n);
                if (n < 0 && errno != EAGAIN && errno != EINTR) closeFd(p.in);
                if (written >= input.size()) closeFd(p.in);
            } else {
                int& fd = kinds[i] == 1 ? p.out : p.err;
                ssize_t n = ::read(fd, chunk, sizeof chunk);
                if (n > 0) {
                    (kinds[i] == 1 ? result.out : result.err).append(chunk, static_cast<std::size_t>(n));
                } else if (n == 0 || (errno != EAGAIN && errno != EINTR)) {
                    closeFd(fd);
                }
            }
        }
    }
    if (result.timedOut) stopHard(p, 500);
    closeFd(p.in);
    closeFd(p.out);
    closeFd(p.err);
    reap(p, true);
    result.code = p.code;
    result.sig = p.sig;
    clearError();
    long long id = g_nextResult++;
    g_results[id] = std::move(result);
    return id;
}

long long capture(const kc::String& command, const std::vector<kc::String>& args, const kc::String& input,
                  long long timeoutMs) {
    return captureImpl(command.data, plain(args), "", {}, input.data, timeoutMs, false);
}

long long captureWith(const kc::String& command, const std::vector<kc::String>& args, const kc::String& cwd,
                      const std::vector<kc::String>& env, const kc::String& input, long long timeoutMs, bool mergeErr) {
    return captureImpl(command.data, plain(args), cwd.data, plain(env), input.data, timeoutMs, mergeErr);
}

long long captureShell(const kc::String& commandLine, const kc::String& input, long long timeoutMs) {
    return captureImpl("/bin/sh", {"-c", commandLine.data}, "", {}, input.data, timeoutMs, false);
}

static Result& resultFor(long long handle) {
    auto found = g_results.find(handle);
    if (found == g_results.end()) kc::fatal("invalid capture result handle " + std::to_string(handle));
    return found->second;
}

kc::String resultOutput(long long handle) { return kc::String(resultFor(handle).out); }
kc::String resultErrors(long long handle) { return kc::String(resultFor(handle).err); }
long long resultCode(long long handle) { return resultFor(handle).code; }
long long resultSignal(long long handle) { return resultFor(handle).sig; }
bool resultTimedOut(long long handle) { return resultFor(handle).timedOut; }
void resultRelease(long long handle) { g_results.erase(handle); }

// ---- long running processes ----------------------------------------------------------

long long start(const kc::String& command, const std::vector<kc::String>& args, const kc::String& cwd,
                const std::vector<kc::String>& env, long long flags) {
    Proc p;
    if (!launch(command.data, plain(args), cwd.data, plain(env), flags, p)) return -1;
    clearError();
    return registerProc(std::move(p));
}

long long spawn(const kc::String& command, const std::vector<kc::String>& args) {
    return start(command, args, kc::String(""), {}, 0);
}

long long startShell(const kc::String& commandLine, long long flags) {
    return start(kc::String("/bin/sh"), {kc::String("-c"), commandLine}, kc::String(""), {}, flags);
}

long long processId(long long handle) { return procFor(handle).pid; }

bool isRunning(long long handle) { return !reap(procFor(handle), false); }

long long waitProcess(long long handle) {
    Proc& p = procFor(handle);
    reap(p, true);
    return p.code;
}

bool waitProcessTimeout(long long handle, long long timeoutMs) {
    return waitDeadline(procFor(handle), timeoutMs);
}

// -1 while it is still running, otherwise the exit code.
long long pollProcess(long long handle) {
    Proc& p = procFor(handle);
    return reap(p, false) ? p.code : -1;
}

long long exitCode(long long handle) { return pollProcess(handle); }
long long exitSignal(long long handle) {
    Proc& p = procFor(handle);
    reap(p, false);
    return p.sig;
}

long long writeInput(long long handle, const kc::String& data) {
    Proc& p = procFor(handle);
    if (p.in < 0) {
        setError("the process input is not open (start it with flagPipeIn, or it was closed)");
        return -1;
    }
    std::size_t sent = 0;
    while (sent < data.data.size()) {
        ssize_t n = ::write(p.in, data.data.data() + sent, data.data.size() - sent);
        if (n < 0) {
            if (errno == EINTR) continue;
            if (errno == EAGAIN) {
                struct pollfd fd = {p.in, POLLOUT, 0};
                ::poll(&fd, 1, 100);
                continue;
            }
            setErrno("cannot write to the process input");
            return -1;
        }
        sent += static_cast<std::size_t>(n);
    }
    return static_cast<long long>(sent);
}

void closeInput(long long handle) { closeFd(procFor(handle).in); }

// 1 = got data, 0 = timed out, -1 = end of stream.
static int fillBuffer(Proc& p, bool errStream, long long timeoutMs) {
    int& fd = errStream ? p.err : p.out;
    bool& eof = errStream ? p.errEof : p.outEof;
    std::string& buf = errStream ? p.errBuf : p.outBuf;
    if (eof || fd < 0) return -1;
    struct pollfd pfd = {fd, POLLIN, 0};
    int ready;
    do {
        ready = ::poll(&pfd, 1, timeoutMs < 0 ? -1 : static_cast<int>(timeoutMs));
    } while (ready < 0 && errno == EINTR);
    if (ready <= 0) return 0;
    char chunk[16384];
    ssize_t n = ::read(fd, chunk, sizeof chunk);
    if (n > 0) {
        buf.append(chunk, static_cast<std::size_t>(n));
        return 1;
    }
    if (n < 0 && (errno == EAGAIN || errno == EINTR)) return 0;
    eof = true;
    closeFd(fd);
    return -1;
}

static kc::String readStream(long long handle, bool errStream, long long maxBytes, long long timeoutMs) {
    if (maxBytes < 0) kc::fatal("exec read size cannot be negative");
    Proc& p = procFor(handle);
    std::string& buf = errStream ? p.errBuf : p.outBuf;
    if (buf.empty()) fillBuffer(p, errStream, timeoutMs);
    std::size_t take = std::min<std::size_t>(buf.size(), static_cast<std::size_t>(maxBytes));
    std::string result = buf.substr(0, take);
    buf.erase(0, take);
    return kc::String(result);
}

static kc::String readLineStream(long long handle, bool errStream, long long timeoutMs) {
    Proc& p = procFor(handle);
    std::string& buf = errStream ? p.errBuf : p.outBuf;
    long long deadline = timeoutMs >= 0 ? nowMs() + timeoutMs : -1;
    while (buf.find('\n') == std::string::npos) {
        long long left = -1;
        if (deadline >= 0) {
            left = deadline - nowMs();
            if (left < 0) left = 0;
        }
        int state = fillBuffer(p, errStream, left);
        if (state < 0) {
            std::string rest = buf;
            buf.clear();
            if (!rest.empty() && rest.back() == '\r') rest.pop_back();
            return kc::String(rest);
        }
        if (state == 0 && deadline >= 0 && nowMs() >= deadline) return kc::String("");
    }
    std::size_t at = buf.find('\n');
    std::string line = buf.substr(0, at);
    buf.erase(0, at + 1);
    if (!line.empty() && line.back() == '\r') line.pop_back();
    return kc::String(line);
}

kc::String readOutput(long long handle, long long maxBytes, long long timeoutMs) {
    return readStream(handle, false, maxBytes, timeoutMs);
}
kc::String readErrors(long long handle, long long maxBytes, long long timeoutMs) {
    return readStream(handle, true, maxBytes, timeoutMs);
}
kc::String readOutputLine(long long handle, long long timeoutMs) { return readLineStream(handle, false, timeoutMs); }
kc::String readErrorLine(long long handle, long long timeoutMs) { return readLineStream(handle, true, timeoutMs); }
bool outputEof(long long handle) {
    Proc& p = procFor(handle);
    return p.outEof && p.outBuf.empty();
}
bool errorsEof(long long handle) {
    Proc& p = procFor(handle);
    return p.errEof && p.errBuf.empty();
}

// ---- signals -------------------------------------------------------------------------

long long signalNumber(const kc::String& name) {
    std::string n;
    for (char c : name.data) n += static_cast<char>(std::toupper(static_cast<unsigned char>(c)));
    if (n.compare(0, 3, "SIG") == 0) n = n.substr(3);
    if (n == "HUP") return SIGHUP;
    if (n == "INT") return SIGINT;
    if (n == "QUIT") return SIGQUIT;
    if (n == "KILL") return SIGKILL;
    if (n == "USR1") return SIGUSR1;
    if (n == "USR2") return SIGUSR2;
    if (n == "TERM") return SIGTERM;
    if (n == "CONT") return SIGCONT;
    if (n == "STOP") return SIGSTOP;
    if (n == "TSTP") return SIGTSTP;
    if (n == "ALRM") return SIGALRM;
    return -1;
}

bool signalProcess(long long handle, long long signalValue) {
    Proc& p = procFor(handle);
    if (reap(p, false)) {
        setError("the process already finished");
        return false;
    }
    if (::kill(p.pid, static_cast<int>(signalValue)) != 0) {
        setErrno("cannot signal the process");
        return false;
    }
    return true;
}

// Signals the whole process group. Only meaningful for processes started with flagDetach.
bool signalGroup(long long handle, long long signalValue) {
    Proc& p = procFor(handle);
    if (reap(p, false)) {
        setError("the process already finished");
        return false;
    }
    if (::kill(-p.pid, static_cast<int>(signalValue)) != 0) {
        setErrno("cannot signal the process group");
        return false;
    }
    return true;
}

bool terminateProcess(long long handle) { return signalProcess(handle, SIGTERM); }
bool killProcess(long long handle) { return signalProcess(handle, SIGKILL); }

// SIGTERM, wait up to graceMs, then SIGKILL. Returns the exit code.
long long stopProcess(long long handle, long long graceMs) {
    Proc& p = procFor(handle);
    stopHard(p, graceMs);
    return p.code;
}

void releaseProcess(long long handle) {
    auto found = g_procs.find(handle);
    if (found == g_procs.end()) return;
    Proc& p = found->second;
    closeFd(p.in);
    closeFd(p.out);
    closeFd(p.err);
    reap(p, false);
    g_procs.erase(found);
}

// ---- environment and system -------------------------------------------------------------

kc::String which(const kc::String& name) { return kc::String(resolveExecutable(name.data)); }
bool isExecutable(const kc::String& path) { return !resolveExecutable(path.data).empty(); }

kc::String getEnv(const kc::String& name) {
    const char* value = std::getenv(name.data.c_str());
    return kc::String(value ? value : "");
}
bool hasEnv(const kc::String& name) { return std::getenv(name.data.c_str()) != nullptr; }
bool setEnv(const kc::String& name, const kc::String& value) {
    if (name.data.empty() || name.data.find('=') != std::string::npos) {
        setError("invalid environment variable name");
        return false;
    }
    return ::setenv(name.data.c_str(), value.data.c_str(), 1) == 0;
}
bool unsetEnv(const kc::String& name) { return ::unsetenv(name.data.c_str()) == 0; }
std::vector<kc::String> envList() {
    std::vector<kc::String> out;
    for (char** e = environ; e && *e; ++e) out.push_back(kc::String(std::string(*e)));
    return out;
}

kc::String workingDir() { return kc::String(currentDir()); }
bool changeDir(const kc::String& path) {
    if (::chdir(path.data.c_str()) != 0) {
        setErrno("cannot change directory to '" + path.data + "'");
        return false;
    }
    return true;
}
long long currentPid() { return static_cast<long long>(::getpid()); }
long long parentPid() { return static_cast<long long>(::getppid()); }

// Replaces the current program with another one. Only returns (false) on failure.
bool replaceProcess(const kc::String& command, const std::vector<kc::String>& args) {
    std::string exe = resolveExecutable(command.data);
    if (exe.empty()) {
        setError("cannot execute '" + command.data + "': command not found or not executable");
        return false;
    }
    std::vector<std::string> store;
    store.push_back(command.data);
    for (const kc::String& a : args) store.push_back(a.data);
    std::vector<char*> ptrs;
    for (std::string& s : store) ptrs.push_back(&s[0]);
    ptrs.push_back(nullptr);
    std::cout.flush();
    std::cerr.flush();
    ::signal(SIGPIPE, SIG_DFL);
    ::execv(exe.c_str(), ptrs.data());
    setErrno("cannot execute '" + command.data + "'");
    return false;
}

}  // namespace kc_sys_exec
