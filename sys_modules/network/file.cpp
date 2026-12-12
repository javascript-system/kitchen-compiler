#if defined(_WIN32)
#error "the network module is not supported on Windows yet (it needs POSIX sockets)"
#else
#include <arpa/inet.h>
#include <dlfcn.h>
#include <fcntl.h>
#include <netdb.h>
#include <netinet/in.h>
#include <netinet/tcp.h>
#include <poll.h>
#include <signal.h>
#include <sys/socket.h>
#include <sys/types.h>
#include <unistd.h>
#endif
#ifndef MSG_NOSIGNAL
#define MSG_NOSIGNAL 0
#endif

namespace kc_sys_network {

// Error model: network problems (DNS, refused connection, timeout, bad certificate,
// broken response) never stop the program. The call returns -1 / false / "" and
// lastError() says why; errorKind() gives a short category you can branch on:
//   "dns", "connect", "timeout", "tls", "protocol", "io", "url", "limit", "file".
// A response with status 404 or 500 is NOT an error: you get a normal response handle.
// Programming mistakes (unknown handle, negative size) stop the program with a
// runtime error, like an out-of-range index does.

static std::string g_error;
static std::string g_kind;

static bool setErr(const std::string& kind, const std::string& message) {
    g_kind = kind;
    g_error = message;
    return false;
}
static void clearErr() {
    g_kind.clear();
    g_error.clear();
}

kc::String lastError() { return kc::String(g_error); }
kc::String errorKind() { return kc::String(g_kind); }
void clearError() { clearErr(); }

// ---- small helpers ----------------------------------------------------------------------

static long long nowMs() {
    return std::chrono::duration_cast<std::chrono::milliseconds>(
               std::chrono::steady_clock::now().time_since_epoch()).count();
}

static std::string lower(std::string s) {
    for (char& c : s) c = static_cast<char>(std::tolower(static_cast<unsigned char>(c)));
    return s;
}

static std::string trim(const std::string& s) {
    std::size_t a = 0, b = s.size();
    while (a < b && (s[a] == ' ' || s[a] == '\t' || s[a] == '\r' || s[a] == '\n')) ++a;
    while (b > a && (s[b - 1] == ' ' || s[b - 1] == '\t' || s[b - 1] == '\r' || s[b - 1] == '\n')) --b;
    return s.substr(a, b - a);
}

static void ignoreSigpipe() {
    static bool done = false;
    if (!done) {
        done = true;
        ::signal(SIGPIPE, SIG_IGN);
    }
}

typedef std::vector<std::pair<std::string, std::string>> HeaderList;

static std::string headerGet(const HeaderList& list, const std::string& name) {
    std::string wanted = lower(name), joined;
    bool first = true;
    for (const auto& entry : list) {
        if (lower(entry.first) != wanted) continue;
        if (!first) joined += ", ";
        joined += entry.second;
        first = false;
    }
    return joined;
}

static bool headerHas(const HeaderList& list, const std::string& name) {
    std::string wanted = lower(name);
    for (const auto& entry : list) {
        if (lower(entry.first) == wanted) return true;
    }
    return false;
}

static void headerSet(HeaderList& list, const std::string& name, const std::string& value) {
    std::string wanted = lower(name);
    for (auto it = list.begin(); it != list.end();) {
        if (lower(it->first) == wanted) it = list.erase(it);
        else ++it;
    }
    list.emplace_back(name, value);
}

static void headerRemove(HeaderList& list, const std::string& name) {
    std::string wanted = lower(name);
    for (auto it = list.begin(); it != list.end();) {
        if (lower(it->first) == wanted) it = list.erase(it);
        else ++it;
    }
}

// "Name: value" strings, the way headers are written in Kitchen.
static bool parseHeaderLine(const std::string& line, std::string& name, std::string& value) {
    std::size_t colon = line.find(':');
    if (colon == std::string::npos || colon == 0) return false;
    name = trim(line.substr(0, colon));
    value = trim(line.substr(colon + 1));
    return !name.empty() && name.find_first_of(" \t\r\n") == std::string::npos;
}

// ---- URLs -----------------------------------------------------------------------------------

static std::string encodeUrl(const std::string& text) {
    static const char* hex = "0123456789ABCDEF";
    std::string out;
    for (unsigned char c : text) {
        if (std::isalnum(c) || c == '-' || c == '_' || c == '.' || c == '~') {
            out += static_cast<char>(c);
        } else {
            out += '%';
            out += hex[c >> 4];
            out += hex[c & 15];
        }
    }
    return out;
}

static int hexDigit(char c) {
    if (c >= '0' && c <= '9') return c - '0';
    if (c >= 'a' && c <= 'f') return c - 'a' + 10;
    if (c >= 'A' && c <= 'F') return c - 'A' + 10;
    return -1;
}

static std::string decodeUrl(const std::string& text, bool plusIsSpace) {
    std::string out;
    for (std::size_t i = 0; i < text.size(); ++i) {
        if (text[i] == '%' && i + 2 < text.size() + 0 && hexDigit(text[i + 1]) >= 0 && hexDigit(text[i + 2]) >= 0) {
            out += static_cast<char>(hexDigit(text[i + 1]) * 16 + hexDigit(text[i + 2]));
            i += 2;
        } else if (text[i] == '+' && plusIsSpace) {
            out += ' ';
        } else {
            out += text[i];
        }
    }
    return out;
}

kc::String urlEncode(const kc::String& text) { return kc::String(encodeUrl(text.data)); }
kc::String urlDecode(const kc::String& text) { return kc::String(decodeUrl(text.data, false)); }

struct Url {
    std::string scheme, user, password, host, path = "/", query, fragment;
    int port = 0;
    bool hasUser = false;
};

static bool isIpLiteral(const std::string& host) {
    unsigned char buf[sizeof(struct in6_addr)];
    return ::inet_pton(AF_INET, host.c_str(), buf) == 1 || ::inet_pton(AF_INET6, host.c_str(), buf) == 1;
}

static bool parseUrl(const std::string& text, Url& url) {
    std::size_t scheme = text.find("://");
    if (scheme == std::string::npos) return setErr("url", "invalid URL '" + text + "': missing scheme (use http:// or https://)");
    url = Url();
    url.scheme = lower(text.substr(0, scheme));
    if (url.scheme != "http" && url.scheme != "https") {
        return setErr("url", "unsupported URL scheme '" + url.scheme + "' (only http and https)");
    }
    std::string rest = text.substr(scheme + 3);
    std::size_t hash = rest.find('#');
    if (hash != std::string::npos) {
        url.fragment = rest.substr(hash + 1);
        rest = rest.substr(0, hash);
    }
    std::size_t slash = rest.find_first_of("/?");
    std::string authority = slash == std::string::npos ? rest : rest.substr(0, slash);
    std::string tail = slash == std::string::npos ? "" : rest.substr(slash);
    std::size_t at = authority.rfind('@');
    if (at != std::string::npos) {
        std::string info = authority.substr(0, at);
        authority = authority.substr(at + 1);
        std::size_t colon = info.find(':');
        url.hasUser = true;
        url.user = decodeUrl(colon == std::string::npos ? info : info.substr(0, colon), false);
        url.password = colon == std::string::npos ? "" : decodeUrl(info.substr(colon + 1), false);
    }
    std::string portText;
    if (!authority.empty() && authority[0] == '[') {
        std::size_t close = authority.find(']');
        if (close == std::string::npos) return setErr("url", "invalid URL '" + text + "': unterminated [ in host");
        url.host = authority.substr(1, close - 1);
        if (close + 1 < authority.size()) {
            if (authority[close + 1] != ':') return setErr("url", "invalid URL '" + text + "'");
            portText = authority.substr(close + 2);
        }
    } else {
        std::size_t colon = authority.rfind(':');
        if (colon == std::string::npos) {
            url.host = authority;
        } else {
            url.host = authority.substr(0, colon);
            portText = authority.substr(colon + 1);
        }
    }
    if (url.host.empty()) return setErr("url", "invalid URL '" + text + "': missing host");
    url.port = url.scheme == "https" ? 443 : 80;
    if (!portText.empty()) {
        for (char c : portText) {
            if (c < '0' || c > '9') return setErr("url", "invalid URL '" + text + "': bad port");
        }
        long port = std::atol(portText.c_str());
        if (port < 1 || port > 65535) return setErr("url", "invalid URL '" + text + "': port out of range");
        url.port = static_cast<int>(port);
    }
    std::size_t q = tail.find('?');
    if (q == std::string::npos) {
        url.path = tail.empty() ? "/" : tail;
    } else {
        url.path = tail.substr(0, q);
        if (url.path.empty()) url.path = "/";
        url.query = tail.substr(q + 1);
    }
    return true;
}

static std::string authorityOf(const Url& url, bool withDefaultPort) {
    std::string host = url.host.find(':') != std::string::npos ? "[" + url.host + "]" : url.host;
    bool isDefault = (url.scheme == "https" && url.port == 443) || (url.scheme == "http" && url.port == 80);
    return (isDefault && !withDefaultPort) ? host : host + ":" + std::to_string(url.port);
}

static std::string urlToString(const Url& url) {
    std::string out = url.scheme + "://";
    if (url.hasUser) {
        out += encodeUrl(url.user);
        if (!url.password.empty()) out += ":" + encodeUrl(url.password);
        out += "@";
    }
    out += authorityOf(url, false) + url.path;
    if (!url.query.empty()) out += "?" + url.query;
    return out;
}

static std::string removeDotSegments(const std::string& path) {
    std::vector<std::string> parts;
    std::size_t i = 0;
    bool trailing = false;
    while (i <= path.size()) {
        std::size_t next = path.find('/', i);
        if (next == std::string::npos) next = path.size();
        std::string seg = path.substr(i, next - i);
        trailing = false;
        if (seg == "..") {
            if (!parts.empty()) parts.pop_back();
            trailing = true;
        } else if (seg == ".") {
            trailing = true;
        } else if (!seg.empty()) {
            parts.push_back(seg);
        }
        i = next + 1;
    }
    std::string out;
    for (const std::string& p : parts) out += "/" + p;
    if (out.empty()) out = "/";
    else if (trailing || (!path.empty() && path.back() == '/')) out += "/";
    return out;
}

static std::string resolveAgainst(const Url& base, const std::string& reference) {
    if (reference.find("://") != std::string::npos) return reference;
    Url out = base;
    out.fragment.clear();
    if (reference.compare(0, 2, "//") == 0) return base.scheme + ":" + reference;
    if (reference.empty()) return urlToString(out);
    std::string ref = reference;
    std::size_t hash = ref.find('#');
    if (hash != std::string::npos) ref = ref.substr(0, hash);
    if (ref[0] == '?') {
        out.query = ref.substr(1);
        return urlToString(out);
    }
    std::string pathPart = ref, queryPart;
    std::size_t q = ref.find('?');
    if (q != std::string::npos) {
        pathPart = ref.substr(0, q);
        queryPart = ref.substr(q + 1);
    }
    if (pathPart[0] == '/') {
        out.path = removeDotSegments(pathPart);
    } else {
        std::size_t slash = base.path.rfind('/');
        out.path = removeDotSegments(base.path.substr(0, slash + 1) + pathPart);
    }
    out.query = queryPart;
    return urlToString(out);
}

// part: scheme, host, port, path, query, fragment, user, password, origin
kc::String urlPart(const kc::String& text, const kc::String& part) {
    Url url;
    if (!parseUrl(text.data, url)) return kc::String("");
    clearErr();
    const std::string& p = part.data;
    if (p == "scheme") return kc::String(url.scheme);
    if (p == "host") return kc::String(url.host);
    if (p == "port") return kc::String(std::to_string(url.port));
    if (p == "path") return kc::String(url.path);
    if (p == "query") return kc::String(url.query);
    if (p == "fragment") return kc::String(url.fragment);
    if (p == "user") return kc::String(url.user);
    if (p == "password") return kc::String(url.password);
    if (p == "origin") return kc::String(url.scheme + "://" + authorityOf(url, false));
    setErr("url", "unknown URL part '" + p + "'");
    return kc::String("");
}

kc::String resolveUrl(const kc::String& base, const kc::String& reference) {
    Url url;
    if (!parseUrl(base.data, url)) return kc::String("");
    clearErr();
    return kc::String(resolveAgainst(url, reference.data));
}

// Joins "name=value" pairs, encoding both sides. Pass names and values as two vectors.
kc::String buildQuery(const std::vector<kc::String>& names, const std::vector<kc::String>& values) {
    if (names.size() != values.size()) kc::fatal("network::buildQuery needs the same number of names and values");
    std::string out;
    for (std::size_t i = 0; i < names.size(); ++i) {
        if (i) out += "&";
        out += encodeUrl(names[i].data) + "=" + encodeUrl(values[i].data);
    }
    return kc::String(out);
}

// ---- TLS through the system OpenSSL, loaded at run time ----------------------------------------
// Nothing to link: if libssl is installed, https works; if not, https calls fail with a
// clear message and plain http keeps working.

struct OpenSsl {
    bool tried = false;
    bool ok = false;
    bool v3 = false;
    std::string name;
    std::string error;
    void* ssl = nullptr;
    void* crypto = nullptr;
    int (*init)(unsigned long long, const void*) = nullptr;
    const void* (*clientMethod)() = nullptr;
    void* (*ctxNew)(const void*) = nullptr;
    void (*ctxFree)(void*) = nullptr;
    long (*ctxCtrl)(void*, int, long, void*) = nullptr;
    unsigned long (*ctxSetOptions)(void*, unsigned long) = nullptr;
    int (*ctxDefaultPaths)(void*) = nullptr;
    int (*ctxLoadLocations)(void*, const char*, const char*) = nullptr;
    void (*ctxSetVerify)(void*, int, void*) = nullptr;
    void* (*sslNew)(void*) = nullptr;
    void (*sslFree)(void*) = nullptr;
    int (*setFd)(void*, int) = nullptr;
    int (*connect)(void*) = nullptr;
    int (*readFn)(void*, void*, int) = nullptr;
    int (*writeFn)(void*, const void*, int) = nullptr;
    int (*pending)(const void*) = nullptr;
    int (*shutdownFn)(void*) = nullptr;
    long (*ctrl)(void*, int, long, void*) = nullptr;
    int (*setHost)(void*, const char*) = nullptr;
    void* (*getParam)(void*) = nullptr;
    int (*setIp)(void*, const char*) = nullptr;
    long (*verifyResult)(const void*) = nullptr;
    int (*getError)(const void*, int) = nullptr;
    unsigned long (*errGet)() = nullptr;
    void (*errString)(unsigned long, char*, std::size_t) = nullptr;
};

static OpenSsl g_tls;

template <class F>
static bool bindSymbol(void* a, void* b, const char* name, F& fn) {
    void* p = a ? ::dlsym(a, name) : nullptr;
    if (!p && b) p = ::dlsym(b, name);
    fn = reinterpret_cast<F>(p);
    return p != nullptr;
}

static bool loadTls() {
    if (g_tls.tried) return g_tls.ok;
    g_tls.tried = true;
    const char* names[] = {"libssl.so.3", "libssl.so.1.1", "libssl.so", "/opt/homebrew/lib/libssl.3.dylib",
                           "/opt/homebrew/opt/openssl@3/lib/libssl.3.dylib", "/usr/local/lib/libssl.3.dylib",
                           "/usr/local/opt/openssl@3/lib/libssl.3.dylib", "libssl.3.dylib", "libssl.dylib"};
    for (const char* n : names) {
        g_tls.ssl = ::dlopen(n, RTLD_NOW | RTLD_LOCAL);
        if (g_tls.ssl) {
            g_tls.name = n;
            break;
        }
    }
    if (!g_tls.ssl) {
        g_tls.error = "https needs the OpenSSL library (libssl 1.1 or 3), and it was not found on this system";
        return false;
    }
    std::string cryptoName = g_tls.name;
    std::size_t at = cryptoName.rfind("libssl");
    if (at != std::string::npos) cryptoName.replace(at, 6, "libcrypto");
    g_tls.crypto = ::dlopen(cryptoName.c_str(), RTLD_NOW | RTLD_LOCAL);
    void *s = g_tls.ssl, *c = g_tls.crypto;
    bool ok = bindSymbol(s, c, "OPENSSL_init_ssl", g_tls.init) && bindSymbol(s, c, "TLS_client_method", g_tls.clientMethod) &&
              bindSymbol(s, c, "SSL_CTX_new", g_tls.ctxNew) && bindSymbol(s, c, "SSL_CTX_free", g_tls.ctxFree) &&
              bindSymbol(s, c, "SSL_CTX_ctrl", g_tls.ctxCtrl) && bindSymbol(s, c, "SSL_CTX_set_options", g_tls.ctxSetOptions) &&
              bindSymbol(s, c, "SSL_CTX_set_default_verify_paths", g_tls.ctxDefaultPaths) &&
              bindSymbol(s, c, "SSL_CTX_load_verify_locations", g_tls.ctxLoadLocations) &&
              bindSymbol(s, c, "SSL_CTX_set_verify", g_tls.ctxSetVerify) && bindSymbol(s, c, "SSL_new", g_tls.sslNew) &&
              bindSymbol(s, c, "SSL_free", g_tls.sslFree) && bindSymbol(s, c, "SSL_set_fd", g_tls.setFd) &&
              bindSymbol(s, c, "SSL_connect", g_tls.connect) && bindSymbol(s, c, "SSL_read", g_tls.readFn) &&
              bindSymbol(s, c, "SSL_write", g_tls.writeFn) && bindSymbol(s, c, "SSL_pending", g_tls.pending) &&
              bindSymbol(s, c, "SSL_shutdown", g_tls.shutdownFn) && bindSymbol(s, c, "SSL_ctrl", g_tls.ctrl) &&
              bindSymbol(s, c, "SSL_set1_host", g_tls.setHost) && bindSymbol(s, c, "SSL_get0_param", g_tls.getParam) &&
              bindSymbol(s, c, "X509_VERIFY_PARAM_set1_ip_asc", g_tls.setIp) &&
              bindSymbol(s, c, "SSL_get_verify_result", g_tls.verifyResult) &&
              bindSymbol(s, c, "SSL_get_error", g_tls.getError) && bindSymbol(s, c, "ERR_get_error", g_tls.errGet) &&
              bindSymbol(s, c, "ERR_error_string_n", g_tls.errString);
    if (!ok) {
        g_tls.error = "the OpenSSL found (" + g_tls.name + ") is too old or incomplete; version 1.1 or 3 is required";
        return false;
    }
    void* probe = nullptr;
    g_tls.v3 = bindSymbol(s, c, "OPENSSL_version_major", probe);
    g_tls.init(0, nullptr);
    g_tls.ok = true;
    return true;
}

bool tlsAvailable() { return loadTls(); }
kc::String tlsLibrary() { return kc::String(loadTls() ? g_tls.name : g_tls.error); }

static std::string tlsErrorText() {
    unsigned long code = g_tls.errGet();
    if (code == 0) return "unknown TLS error";
    char buffer[256];
    g_tls.errString(code, buffer, sizeof buffer);
    return buffer;
}

// ---- connections --------------------------------------------------------------------------------

struct Conn {
    int fd = -1;
    void* ssl = nullptr;
    void* ctx = nullptr;
    long long deadline = -1;  // absolute (nowMs) time after which every wait fails
    Conn() = default;
    Conn(const Conn&) = delete;
    Conn& operator=(const Conn&) = delete;
    ~Conn() { close(); }

    void close() {
        if (ssl) {
            g_tls.shutdownFn(ssl);
            g_tls.sslFree(ssl);
            ssl = nullptr;
        }
        if (ctx) {
            g_tls.ctxFree(ctx);
            ctx = nullptr;
        }
        if (fd >= 0) {
            ::close(fd);
            fd = -1;
        }
    }

    bool open() const { return fd >= 0; }

    bool pollFor(short events) {
        while (true) {
            long long left = deadline < 0 ? -1 : deadline - nowMs();
            if (deadline >= 0 && left <= 0) return setErr("timeout", "the operation timed out");
            struct pollfd p = {fd, events, 0};
            int r = ::poll(&p, 1, left < 0 ? -1 : static_cast<int>(std::min<long long>(left, 1000000)));
            if (r > 0) return true;
            if (r == 0) return setErr("timeout", "the operation timed out");
            if (errno != EINTR) return setErr("io", std::string("poll failed: ") + std::strerror(errno));
        }
    }

    // >0 bytes, 0 end of stream, -1 error (see lastError()).
    long read(char* buffer, std::size_t size) {
        if (ssl) {
            while (true) {
                int r = g_tls.readFn(ssl, buffer, static_cast<int>(std::min<std::size_t>(size, 1 << 20)));
                if (r > 0) return r;
                int e = g_tls.getError(ssl, r);
                if (e == 2) {
                    if (!pollFor(POLLIN)) return -1;
                } else if (e == 3) {
                    if (!pollFor(POLLOUT)) return -1;
                } else if (e == 6) {
                    return 0;
                } else if (e == 5 && r == 0) {
                    return 0;
                } else if (e == 5) {
                    setErr("io", std::string("connection error: ") + std::strerror(errno));
                    return -1;
                } else {
                    setErr("tls", tlsErrorText());
                    return -1;
                }
            }
        }
        while (true) {
            ssize_t r = ::recv(fd, buffer, size, 0);
            if (r >= 0) return static_cast<long>(r);
            if (errno == EINTR) continue;
            if (errno == EAGAIN || errno == EWOULDBLOCK) {
                if (!pollFor(POLLIN)) return -1;
                continue;
            }
            setErr("io", std::string("connection error: ") + std::strerror(errno));
            return -1;
        }
    }

    // True when it was already decrypted and buffered, so poll would not see it.
    bool hasPending() const { return ssl && g_tls.pending(ssl) > 0; }

    bool writeAll(const char* data, std::size_t size) {
        std::size_t sent = 0;
        while (sent < size) {
            if (ssl) {
                int r = g_tls.writeFn(ssl, data + sent, static_cast<int>(std::min<std::size_t>(size - sent, 1 << 20)));
                if (r > 0) {
                    sent += static_cast<std::size_t>(r);
                    continue;
                }
                int e = g_tls.getError(ssl, r);
                if (e == 3) {
                    if (!pollFor(POLLOUT)) return false;
                } else if (e == 2) {
                    if (!pollFor(POLLIN)) return false;
                } else if (e == 5) {
                    return setErr("io", std::string("connection error while sending: ") + std::strerror(errno));
                } else {
                    return setErr("tls", tlsErrorText());
                }
                continue;
            }
            ssize_t r = ::send(fd, data + sent, size - sent, MSG_NOSIGNAL);
            if (r >= 0) {
                sent += static_cast<std::size_t>(r);
                continue;
            }
            if (errno == EINTR) continue;
            if (errno == EAGAIN || errno == EWOULDBLOCK) {
                if (!pollFor(POLLOUT)) return false;
                continue;
            }
            return setErr("io", std::string("connection error while sending: ") + std::strerror(errno));
        }
        return true;
    }

    bool writeAll(const std::string& s) { return writeAll(s.data(), s.size()); }

    bool connectTo(const std::string& host, int port, long long connectTimeoutMs) {
        ignoreSigpipe();
        struct addrinfo hints;
        std::memset(&hints, 0, sizeof hints);
        hints.ai_family = AF_UNSPEC;
        hints.ai_socktype = SOCK_STREAM;
        struct addrinfo* list = nullptr;
        int rc = ::getaddrinfo(host.c_str(), std::to_string(port).c_str(), &hints, &list);
        if (rc != 0) return setErr("dns", "cannot resolve '" + host + "': " + ::gai_strerror(rc));
        std::string lastProblem = "no address found";
        std::string lastKind = "connect";
        for (struct addrinfo* a = list; a; a = a->ai_next) {
            int s = ::socket(a->ai_family, a->ai_socktype, a->ai_protocol);
            if (s < 0) continue;
            int flags = ::fcntl(s, F_GETFL);
            ::fcntl(s, F_SETFL, flags | O_NONBLOCK);
            ::fcntl(s, F_SETFD, FD_CLOEXEC);
            int one = 1;
            ::setsockopt(s, IPPROTO_TCP, TCP_NODELAY, &one, sizeof one);
#ifdef SO_NOSIGPIPE
            ::setsockopt(s, SOL_SOCKET, SO_NOSIGPIPE, &one, sizeof one);
#endif
            int r = ::connect(s, a->ai_addr, a->ai_addrlen);
            if (r != 0 && errno == EINPROGRESS) {
                long long saved = deadline;
                long long limit = connectTimeoutMs > 0 ? nowMs() + connectTimeoutMs : -1;
                if (limit >= 0 && (deadline < 0 || limit < deadline)) deadline = limit;
                int savedFd = fd;
                fd = s;
                bool ready = pollFor(POLLOUT);
                fd = savedFd;
                deadline = saved;
                if (!ready) {
                    lastProblem = "connection to '" + host + ":" + std::to_string(port) + "' timed out";
                    lastKind = "timeout";
                    ::close(s);
                    continue;
                }
                int err = 0;
                socklen_t len = sizeof err;
                ::getsockopt(s, SOL_SOCKET, SO_ERROR, &err, &len);
                if (err != 0) {
                    errno = err;
                    r = -1;
                } else {
                    r = 0;
                }
            }
            if (r == 0) {
                ::freeaddrinfo(list);
                fd = s;
                return true;
            }
            lastProblem = "cannot connect to '" + host + ":" + std::to_string(port) + "': " + std::strerror(errno);
            ::close(s);
        }
        ::freeaddrinfo(list);
        return setErr(lastKind, lastProblem);
    }

    bool startTls(const std::string& host, bool verify, const std::string& caFile) {
        if (!loadTls()) return setErr("tls", g_tls.error);
        ctx = g_tls.ctxNew(g_tls.clientMethod());
        if (!ctx) return setErr("tls", tlsErrorText());
        g_tls.ctxCtrl(ctx, 123, 0x0303, nullptr);  // SSL_CTRL_SET_MIN_PROTO_VERSION: TLS 1.2 and up
        if (g_tls.v3) g_tls.ctxSetOptions(ctx, 1UL << 7);  // SSL_OP_IGNORE_UNEXPECTED_EOF
        if (verify) {
            if (!caFile.empty()) {
                if (g_tls.ctxLoadLocations(ctx, caFile.c_str(), nullptr) != 1) {
                    return setErr("tls", "cannot load the certificate file '" + caFile + "'");
                }
            } else {
                g_tls.ctxDefaultPaths(ctx);
            }
            g_tls.ctxSetVerify(ctx, 1, nullptr);
        } else {
            g_tls.ctxSetVerify(ctx, 0, nullptr);
        }
        ssl = g_tls.sslNew(ctx);
        if (!ssl) return setErr("tls", tlsErrorText());
        g_tls.setFd(ssl, fd);
        bool ip = isIpLiteral(host);
        if (!ip) g_tls.ctrl(ssl, 55, 0, const_cast<char*>(host.c_str()));  // SNI
        if (verify) {
            if (ip) g_tls.setIp(g_tls.getParam(ssl), host.c_str());
            else g_tls.setHost(ssl, host.c_str());
        }
        while (true) {
            int r = g_tls.connect(ssl);
            if (r == 1) break;
            int e = g_tls.getError(ssl, r);
            if (e == 2) {
                if (!pollFor(POLLIN)) return false;
            } else if (e == 3) {
                if (!pollFor(POLLOUT)) return false;
            } else if (e == 5 && r == 0) {
                return setErr("tls", "the server closed the connection during the TLS handshake");
            } else if (e == 5) {
                return setErr("io", std::string("connection error during the TLS handshake: ") + std::strerror(errno));
            } else {
                return setErr("tls", "TLS handshake with '" + host + "' failed: " + tlsErrorText());
            }
        }
        if (verify && g_tls.verifyResult(ssl) != 0) {
            return setErr("tls", "certificate verification failed for '" + host + "' (code " +
                                     std::to_string(g_tls.verifyResult(ssl)) + ")");
        }
        return true;
    }
};

// Buffered reading of HTTP messages on top of a connection.
struct Reader {
    Conn& conn;
    std::string buf;
    bool eof = false;
    explicit Reader(Conn& c) : conn(c) {}

    // Appends more data. false = end of stream or error (eof tells which).
    bool fill() {
        if (eof) return false;
        char chunk[65536];
        long n = conn.read(chunk, sizeof chunk);
        if (n > 0) {
            buf.append(chunk, static_cast<std::size_t>(n));
            return true;
        }
        if (n == 0) eof = true;
        return false;
    }

    // Reads up to and including a blank line. Returns the text before it.
    bool readHead(std::string& head, std::size_t limit) {
        std::size_t scanned = 0;
        while (true) {
            std::size_t at = buf.find("\r\n\r\n", scanned > 3 ? scanned - 3 : 0);
            if (at != std::string::npos) {
                head = buf.substr(0, at);
                buf.erase(0, at + 4);
                return true;
            }
            scanned = buf.size();
            if (buf.size() > limit) return setErr("protocol", "the header section is too large");
            if (!fill()) {
                if (!eof) return false;
                if (buf.empty()) return setErr("protocol", "the connection was closed before any data arrived");
                return setErr("protocol", "the connection was closed in the middle of the headers");
            }
        }
    }

    bool readLine(std::string& line) {
        while (true) {
            std::size_t at = buf.find("\r\n");
            if (at != std::string::npos) {
                line = buf.substr(0, at);
                buf.erase(0, at + 2);
                return true;
            }
            if (buf.size() > 65536) return setErr("protocol", "a protocol line is too long");
            if (!fill()) {
                if (eof) return setErr("protocol", "the connection was closed in the middle of the body");
                return false;
            }
        }
    }

    template <class Sink>
    bool take(unsigned long long count, Sink& sink) {
        while (count > 0) {
            if (buf.empty() && !fill()) {
                if (eof) return setErr("protocol", "the connection was closed before the whole body arrived");
                return false;
            }
            std::size_t part = static_cast<std::size_t>(std::min<unsigned long long>(count, buf.size()));
            if (!sink(buf.data(), part)) return false;
            buf.erase(0, part);
            count -= part;
        }
        return true;
    }

    template <class Sink>
    bool takeAll(Sink& sink) {
        while (true) {
            if (!buf.empty()) {
                if (!sink(buf.data(), buf.size())) return false;
                buf.clear();
            }
            if (!fill()) return eof ? true : false;
        }
    }
};

static bool parseHeaderBlock(const std::string& text, std::size_t from, HeaderList& out) {
    std::size_t pos = from;
    while (pos < text.size()) {
        std::size_t end = text.find("\r\n", pos);
        if (end == std::string::npos) end = text.size();
        std::string line = text.substr(pos, end - pos);
        pos = end + 2;
        if (line.empty()) continue;
        if ((line[0] == ' ' || line[0] == '\t') && !out.empty()) {
            out.back().second += " " + trim(line);
            continue;
        }
        std::string name, value;
        if (!parseHeaderLine(line, name, value)) return setErr("protocol", "malformed header line '" + line + "'");
        out.emplace_back(name, value);
    }
    return true;
}

// Reads the body of a message. mode: no body, chunked, fixed length, or until the connection closes.
template <class Sink>
static bool readBody(Reader& r, const HeaderList& headers, bool bodyAllowed, bool untilCloseAllowed, Sink& sink) {
    if (!bodyAllowed) return true;
    std::string te = lower(headerGet(headers, "Transfer-Encoding"));
    if (te.find("chunked") != std::string::npos) {
        while (true) {
            std::string line;
            if (!r.readLine(line)) return false;
            std::size_t semi = line.find(';');
            std::string sizeText = trim(semi == std::string::npos ? line : line.substr(0, semi));
            if (sizeText.empty()) return setErr("protocol", "bad chunk size");
            unsigned long long size = 0;
            for (char c : sizeText) {
                int d = hexDigit(c);
                if (d < 0 || size > (1ULL << 55)) return setErr("protocol", "bad chunk size '" + sizeText + "'");
                size = size * 16 + static_cast<unsigned>(d);
            }
            if (size == 0) {
                while (true) {  // trailers
                    std::string trailer;
                    if (!r.readLine(trailer)) return false;
                    if (trailer.empty()) return true;
                }
            }
            if (!r.take(size, sink)) return false;
            std::string crlf;
            if (!r.readLine(crlf)) return false;
        }
    }
    std::string length = headerGet(headers, "Content-Length");
    if (!length.empty()) {
        std::string digits = trim(length.substr(0, length.find(',')));
        if (digits.empty() || digits.find_first_not_of("0123456789") != std::string::npos) {
            return setErr("protocol", "invalid Content-Length '" + length + "'");
        }
        return r.take(std::strtoull(digits.c_str(), nullptr, 10), sink);
    }
    if (!untilCloseAllowed) return true;
    return r.takeAll(sink);
}

// ---- requests and responses --------------------------------------------------------------------------

struct Request {
    std::string method, url;
    HeaderList headers;
    std::vector<std::pair<std::string, std::string>> query;
    std::string body, bodyFile, outFile, caFile, user, password, bearer;
    bool hasBasic = false, verify = true;
    long long timeoutMs = 30000, connectTimeoutMs = 10000, maxBody = 1LL << 30;
    long long maxRedirects = 10;
};

struct Response {
    int status = 0;
    std::string reason, version, finalUrl, savedTo;
    HeaderList headers;
    std::string body;
    long long redirects = 0, elapsed = 0, bodyBytes = 0;
};

static std::map<long long, Request> g_requests;
static std::map<long long, Response> g_responses;
static long long g_nextRequest = 1, g_nextResponse = 1;

static Request& requestFor(long long id) {
    auto found = g_requests.find(id);
    if (found == g_requests.end()) kc::fatal("invalid request handle " + std::to_string(id));
    return found->second;
}
static Response& responseFor(long long id) {
    auto found = g_responses.find(id);
    if (found == g_responses.end()) kc::fatal("invalid response handle " + std::to_string(id));
    return found->second;
}

static std::string upperCopy(std::string s) {
    for (char& c : s) c = static_cast<char>(std::toupper(static_cast<unsigned char>(c)));
    return s;
}

long long newRequest(const kc::String& method, const kc::String& url) {
    Request r;
    r.method = upperCopy(method.data);
    r.url = url.data;
    long long id = g_nextRequest++;
    g_requests[id] = std::move(r);
    return id;
}

void setHeader(long long id, const kc::String& name, const kc::String& value) {
    headerSet(requestFor(id).headers, name.data, value.data);
}
void addHeader(long long id, const kc::String& name, const kc::String& value) {
    requestFor(id).headers.emplace_back(name.data, value.data);
}
void setBody(long long id, const kc::String& data) {
    Request& r = requestFor(id);
    r.body = data.data;
    r.bodyFile.clear();
}
void setBodyFile(long long id, const kc::String& path) {
    Request& r = requestFor(id);
    r.bodyFile = path.data;
    r.body.clear();
}
// The response body is written to this file instead of being kept in memory.
void setOutputFile(long long id, const kc::String& path) { requestFor(id).outFile = path.data; }
void setQuery(long long id, const kc::String& name, const kc::String& value) {
    requestFor(id).query.emplace_back(name.data, value.data);
}
// Total time for the whole call, redirects included. 0 = no limit.
void setTimeout(long long id, long long ms) {
    if (ms < 0) kc::fatal("network::setTimeout needs a non-negative time");
    requestFor(id).timeoutMs = ms;
}
void setConnectTimeout(long long id, long long ms) {
    if (ms < 0) kc::fatal("network::setConnectTimeout needs a non-negative time");
    requestFor(id).connectTimeoutMs = ms;
}
// 0 turns redirects off: you get the 3xx response itself.
void setMaxRedirects(long long id, long long count) {
    if (count < 0) kc::fatal("network::setMaxRedirects needs a non-negative count");
    requestFor(id).maxRedirects = count;
}
// 0 = no limit.
void setMaxBodySize(long long id, long long bytes) {
    if (bytes < 0) kc::fatal("network::setMaxBodySize needs a non-negative size");
    requestFor(id).maxBody = bytes;
}
void setVerifyTls(long long id, bool verify) { requestFor(id).verify = verify; }
void setCaFile(long long id, const kc::String& path) { requestFor(id).caFile = path.data; }
void setBasicAuth(long long id, const kc::String& user, const kc::String& password) {
    Request& r = requestFor(id);
    r.hasBasic = true;
    r.user = user.data;
    r.password = password.data;
}
void setBearer(long long id, const kc::String& token) { requestFor(id).bearer = token.data; }
void releaseRequest(long long id) { g_requests.erase(id); }

static std::string base64(const std::string& in) {
    static const char* t = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    std::string out;
    std::size_t i = 0;
    for (; i + 2 < in.size(); i += 3) {
        unsigned v = (static_cast<unsigned char>(in[i]) << 16) | (static_cast<unsigned char>(in[i + 1]) << 8) |
                     static_cast<unsigned char>(in[i + 2]);
        out += t[v >> 18]; out += t[(v >> 12) & 63]; out += t[(v >> 6) & 63]; out += t[v & 63];
    }
    if (i + 1 == in.size()) {
        unsigned v = static_cast<unsigned char>(in[i]) << 16;
        out += t[v >> 18]; out += t[(v >> 12) & 63]; out += "==";
    } else if (i + 2 == in.size()) {
        unsigned v = (static_cast<unsigned char>(in[i]) << 16) | (static_cast<unsigned char>(in[i + 1]) << 8);
        out += t[v >> 18]; out += t[(v >> 12) & 63]; out += t[(v >> 6) & 63]; out += '=';
    }
    return out;
}

static bool sameOrigin(const Url& a, const Url& b) {
    return a.scheme == b.scheme && lower(a.host) == lower(b.host) && a.port == b.port;
}

static bool performRequest(const Request& req, Response& resp) {
    long long started = nowMs();
    long long deadline = req.timeoutMs > 0 ? started + req.timeoutMs : -1;
    Url url;
    std::string fullUrl = req.url;
    if (!req.query.empty()) {
        std::string extra;
        for (const auto& pair : req.query) {
            if (!extra.empty()) extra += "&";
            extra += encodeUrl(pair.first) + "=" + encodeUrl(pair.second);
        }
        std::size_t hash = fullUrl.find('#');
        std::string frag = hash == std::string::npos ? "" : fullUrl.substr(hash);
        if (hash != std::string::npos) fullUrl = fullUrl.substr(0, hash);
        fullUrl += (fullUrl.find('?') == std::string::npos ? "?" : "&") + extra + frag;
    }
    if (!parseUrl(fullUrl, url)) return false;
    Url origin = url;
    std::string method = req.method;
    HeaderList headers = req.headers;
    bool sendBody = !req.body.empty() || !req.bodyFile.empty();
    bool credentialsKept = true;
    if (req.hasBasic) {
        headerSet(headers, "Authorization", "Basic " + base64(req.user + ":" + req.password));
    } else if (!req.bearer.empty()) {
        headerSet(headers, "Authorization", "Bearer " + req.bearer);
    } else if (url.hasUser) {
        headerSet(headers, "Authorization", "Basic " + base64(url.user + ":" + url.password));
    }
    unsigned long long fileSize = 0;
    if (!req.bodyFile.empty()) {
        std::ifstream probe(req.bodyFile, std::ios::binary | std::ios::ate);
        if (!probe) return setErr("file", "cannot open '" + req.bodyFile + "' to send as the request body");
        fileSize = static_cast<unsigned long long>(probe.tellg());
    }

    for (long long hop = 0;; ++hop) {
        Conn conn;
        conn.deadline = deadline;
        if (!conn.connectTo(url.host, url.port, req.connectTimeoutMs)) return false;
        if (url.scheme == "https" && !conn.startTls(url.host, req.verify, req.caFile)) return false;

        std::string head = method + " " + url.path + (url.query.empty() ? "" : "?" + url.query) + " HTTP/1.1\r\n";
        head += "Host: " + authorityOf(url, false) + "\r\n";
        for (const auto& h : headers) head += h.first + ": " + h.second + "\r\n";
        if (!headerHas(headers, "User-Agent")) head += "User-Agent: kitchen-network/1.0\r\n";
        if (!headerHas(headers, "Accept")) head += "Accept: */*\r\n";
        if (!headerHas(headers, "Accept-Encoding")) head += "Accept-Encoding: identity\r\n";
        head += "Connection: close\r\n";
        bool wantsLength = sendBody || method == "POST" || method == "PUT" || method == "PATCH";
        unsigned long long length = !req.bodyFile.empty() ? fileSize : req.body.size();
        if (wantsLength && !headerHas(headers, "Content-Length")) head += "Content-Length: " + std::to_string(sendBody ? length : 0) + "\r\n";
        head += "\r\n";
        if (!conn.writeAll(head)) return false;
        if (sendBody) {
            if (!req.bodyFile.empty()) {
                std::ifstream file(req.bodyFile, std::ios::binary);
                char chunk[65536];
                while (file) {
                    file.read(chunk, sizeof chunk);
                    std::streamsize n = file.gcount();
                    if (n > 0 && !conn.writeAll(chunk, static_cast<std::size_t>(n))) return false;
                }
            } else if (!conn.writeAll(req.body)) {
                return false;
            }
        }

        Reader reader(conn);
        std::string text;
        int status = 0;
        HeaderList received;
        std::string reason, version;
        while (true) {  // skips "100 Continue" style interim responses
            if (!reader.readHead(text, 1 << 20)) return false;
            std::size_t eol = text.find("\r\n");
            std::string statusLine = text.substr(0, eol);
            received.clear();
            if (eol != std::string::npos && !parseHeaderBlock(text, eol + 2, received)) return false;
            std::size_t sp1 = statusLine.find(' ');
            if (statusLine.compare(0, 5, "HTTP/") != 0 || sp1 == std::string::npos) {
                return setErr("protocol", "the server did not answer with HTTP (got '" + statusLine.substr(0, 40) + "')");
            }
            version = statusLine.substr(0, sp1);
            std::size_t sp2 = statusLine.find(' ', sp1 + 1);
            std::string code = statusLine.substr(sp1 + 1, sp2 == std::string::npos ? std::string::npos : sp2 - sp1 - 1);
            status = std::atoi(code.c_str());
            reason = sp2 == std::string::npos ? "" : trim(statusLine.substr(sp2 + 1));
            if (status < 100 || status > 999) return setErr("protocol", "invalid status line '" + statusLine + "'");
            if (status >= 100 && status < 200 && status != 101) continue;
            break;
        }

        std::string location = headerGet(received, "Location");
        bool redirect = (status == 301 || status == 302 || status == 303 || status == 307 || status == 308) && !location.empty();
        if (redirect && req.maxRedirects > 0) {
            if (hop >= req.maxRedirects) return setErr("limit", "too many redirects (more than " + std::to_string(req.maxRedirects) + ")");
            Url next;
            if (!parseUrl(resolveAgainst(url, location), next)) return false;
            if (status == 303 || ((status == 301 || status == 302) && method != "GET" && method != "HEAD")) {
                if (method != "HEAD") method = "GET";
                sendBody = false;
                headerRemove(headers, "Content-Type");
                headerRemove(headers, "Content-Length");
            }
            if (!sameOrigin(origin, next) && credentialsKept) {
                headerRemove(headers, "Authorization");
                headerRemove(headers, "Cookie");
                headerRemove(headers, "Proxy-Authorization");
                credentialsKept = false;
            }
            url = next;
            resp.redirects = hop + 1;
            continue;
        }

        resp.status = status;
        resp.reason = reason;
        resp.version = version;
        resp.headers = received;
        resp.finalUrl = urlToString(url);
        bool bodyAllowed = method != "HEAD" && status != 204 && status != 304 && status >= 200;
        std::ofstream out;
        if (!req.outFile.empty()) {
            out.open(req.outFile, std::ios::binary | std::ios::trunc);
            if (!out) return setErr("file", "cannot open '" + req.outFile + "' for writing");
        }
        long long total = 0;
        auto sink = [&](const char* data, std::size_t size) -> bool {
            total += static_cast<long long>(size);
            if (req.maxBody > 0 && total > req.maxBody) {
                return setErr("limit", "the response body is larger than the limit of " + std::to_string(req.maxBody) + " bytes");
            }
            if (out.is_open()) {
                out.write(data, static_cast<std::streamsize>(size));
                if (!out) return setErr("file", "error while writing '" + req.outFile + "'");
            } else {
                resp.body.append(data, size);
            }
            return true;
        };
        if (!readBody(reader, received, bodyAllowed, true, sink)) return false;
        if (out.is_open()) {
            out.close();
            resp.savedTo = req.outFile;
        }
        resp.bodyBytes = total;
        resp.elapsed = nowMs() - started;
        return true;
    }
}

long long sendRequest(long long id) {
    Request& req = requestFor(id);
    Response resp;
    if (!performRequest(req, resp)) return -1;
    clearErr();
    long long handle = g_nextResponse++;
    g_responses[handle] = std::move(resp);
    return handle;
}

static long long quick(const std::string& method, const kc::String& url, const kc::String* body, const kc::String* type) {
    long long id = newRequest(kc::String(method), url);
    if (body) setBody(id, *body);
    if (type && !type->data.empty()) setHeader(id, kc::String("Content-Type"), *type);
    long long response = sendRequest(id);
    releaseRequest(id);
    return response;
}

long long get(const kc::String& url) { return quick("GET", url, nullptr, nullptr); }
long long head(const kc::String& url) { return quick("HEAD", url, nullptr, nullptr); }
long long del(const kc::String& url) { return quick("DELETE", url, nullptr, nullptr); }
long long post(const kc::String& url, const kc::String& body, const kc::String& contentType) {
    return quick("POST", url, &body, &contentType);
}
long long put(const kc::String& url, const kc::String& body, const kc::String& contentType) {
    return quick("PUT", url, &body, &contentType);
}
long long patch(const kc::String& url, const kc::String& body, const kc::String& contentType) {
    return quick("PATCH", url, &body, &contentType);
}

// One call with everything: headers are "Name: value" strings.
long long fetch(const kc::String& method, const kc::String& url, const std::vector<kc::String>& headerLines,
                const kc::String& body) {
    long long id = newRequest(method, url);
    for (const kc::String& line : headerLines) {
        std::string name, value;
        if (!parseHeaderLine(line.data, name, value)) {
            releaseRequest(id);
            setErr("protocol", "invalid header '" + line.data + "' (use \"Name: value\")");
            return -1;
        }
        addHeader(id, kc::String(name), kc::String(value));
    }
    if (!body.data.empty()) setBody(id, body);
    long long response = sendRequest(id);
    releaseRequest(id);
    return response;
}

// Saves the body to a file. Returns the HTTP status (200...), or -1 on a network or file error.
long long download(const kc::String& url, const kc::String& path) {
    long long id = newRequest(kc::String("GET"), url);
    setOutputFile(id, path);
    long long response = sendRequest(id);
    releaseRequest(id);
    if (response < 0) return -1;
    long long code = responseFor(response).status;
    g_responses.erase(response);
    return code;
}

long long status(long long id) { return responseFor(id).status; }
kc::String statusText(long long id) { return kc::String(responseFor(id).reason); }
bool isSuccess(long long id) {
    int s = responseFor(id).status;
    return s >= 200 && s < 300;
}
kc::String body(long long id) { return kc::String(responseFor(id).body); }
long long bodySize(long long id) { return responseFor(id).bodyBytes; }
// Case-insensitive. Repeated headers are joined with ", ".
kc::String header(long long id, const kc::String& name) { return kc::String(headerGet(responseFor(id).headers, name.data)); }
bool hasHeader(long long id, const kc::String& name) { return headerHas(responseFor(id).headers, name.data); }
// Every value of a repeated header (Set-Cookie, for example), one by one.
std::vector<kc::String> headerValues(long long id, const kc::String& name) {
    std::vector<kc::String> out;
    std::string wanted = lower(name.data);
    for (const auto& entry : responseFor(id).headers) {
        if (lower(entry.first) == wanted) out.push_back(kc::String(entry.second));
    }
    return out;
}
std::vector<kc::String> headers(long long id) {
    std::vector<kc::String> out;
    for (const auto& entry : responseFor(id).headers) out.push_back(kc::String(entry.first + ": " + entry.second));
    return out;
}
kc::String finalUrl(long long id) { return kc::String(responseFor(id).finalUrl); }
long long redirectCount(long long id) { return responseFor(id).redirects; }
long long elapsedMs(long long id) { return responseFor(id).elapsed; }
void releaseResponse(long long id) { g_responses.erase(id); }

// ---- raw TCP ----------------------------------------------------------------------------------------

static std::map<long long, std::unique_ptr<Conn>> g_tcp;
static std::map<long long, std::string> g_tcpBuf;
static long long g_nextTcp = 1;

static Conn& tcpFor(long long id) {
    auto found = g_tcp.find(id);
    if (found == g_tcp.end()) kc::fatal("invalid or closed TCP handle " + std::to_string(id));
    return *found->second;
}

long long tcpConnect(const kc::String& host, long long port, long long timeoutMs, bool tls) {
    if (port < 1 || port > 65535) kc::fatal("network::tcpConnect: port " + std::to_string(port) + " is out of range");
    auto conn = std::make_unique<Conn>();
    if (timeoutMs > 0) conn->deadline = nowMs() + timeoutMs;
    if (!conn->connectTo(host.data, static_cast<int>(port), timeoutMs)) return -1;
    if (tls && !conn->startTls(host.data, true, "")) return -1;
    conn->deadline = -1;
    long long id = g_nextTcp++;
    g_tcp[id] = std::move(conn);
    clearErr();
    return id;
}

long long tcpSend(long long id, const kc::String& data) {
    Conn& c = tcpFor(id);
    c.deadline = nowMs() + 30000;
    bool ok = c.writeAll(data.data);
    c.deadline = -1;
    return ok ? static_cast<long long>(data.data.size()) : -1;
}

// Waits up to timeoutMs for data (-1 = forever). Returns "" on timeout, error or end of stream:
// use tcpIsOpen and lastError to tell them apart.
kc::String tcpReceive(long long id, long long maxBytes, long long timeoutMs) {
    if (maxBytes < 0) kc::fatal("network::tcpReceive needs a non-negative size");
    Conn& c = tcpFor(id);
    std::string& pending = g_tcpBuf[id];
    if (pending.empty()) {
        c.deadline = timeoutMs >= 0 ? nowMs() + timeoutMs : -1;
        char chunk[65536];
        long n = c.hasPending() ? c.read(chunk, sizeof chunk) : c.read(chunk, sizeof chunk);
        c.deadline = -1;
        if (n > 0) {
            pending.assign(chunk, static_cast<std::size_t>(n));
            clearErr();
        } else if (n == 0) {
            c.close();
            g_tcpBuf.erase(id);
            setErr("io", "the connection was closed by the other side");
            return kc::String("");
        } else {
            return kc::String("");
        }
    }
    std::size_t take = std::min<std::size_t>(pending.size(), static_cast<std::size_t>(maxBytes));
    std::string out = pending.substr(0, take);
    pending.erase(0, take);
    return kc::String(out);
}

kc::String tcpReceiveLine(long long id, long long timeoutMs) {
    Conn& c = tcpFor(id);
    std::string& pending = g_tcpBuf[id];
    long long deadline = timeoutMs >= 0 ? nowMs() + timeoutMs : -1;
    while (pending.find('\n') == std::string::npos) {
        c.deadline = deadline;
        char chunk[65536];
        long n = c.read(chunk, sizeof chunk);
        c.deadline = -1;
        if (n > 0) {
            pending.append(chunk, static_cast<std::size_t>(n));
        } else if (n == 0) {
            std::string rest = pending;
            pending.clear();
            c.close();
            if (!rest.empty() && rest.back() == '\r') rest.pop_back();
            return kc::String(rest);
        } else {
            return kc::String("");
        }
    }
    std::size_t at = pending.find('\n');
    std::string line = pending.substr(0, at);
    pending.erase(0, at + 1);
    if (!line.empty() && line.back() == '\r') line.pop_back();
    clearErr();
    return kc::String(line);
}

bool tcpIsOpen(long long id) {
    auto found = g_tcp.find(id);
    return found != g_tcp.end() && found->second->open();
}

void tcpClose(long long id) {
    g_tcp.erase(id);
    g_tcpBuf.erase(id);
}

// ---- HTTP server -------------------------------------------------------------------------------------------
// A small blocking server: ask for the next request, answer it, repeat. Plain http only.

struct Server {
    int fd = -1;
    int port = 0;
};

struct Incoming {
    std::unique_ptr<Conn> conn;
    std::string method, target, path, query, version, client, body;
    HeaderList headers;
    bool answered = false;
};

static std::map<long long, Server> g_servers;
static std::map<long long, std::unique_ptr<Incoming>> g_incoming;
static long long g_nextServer = 1, g_nextIncoming = 1;

static Incoming& incomingFor(long long id) {
    auto found = g_incoming.find(id);
    if (found == g_incoming.end()) kc::fatal("invalid or finished request handle " + std::to_string(id));
    return *found->second;
}

// host "" means 127.0.0.1 (this computer only). Use "0.0.0.0" to accept other machines. port 0 picks a free port.
long long startServer(const kc::String& host, long long port) {
    if (port < 0 || port > 65535) kc::fatal("network::startServer: port " + std::to_string(port) + " is out of range");
    ignoreSigpipe();
    struct addrinfo hints;
    std::memset(&hints, 0, sizeof hints);
    hints.ai_family = AF_UNSPEC;
    hints.ai_socktype = SOCK_STREAM;
    hints.ai_flags = AI_PASSIVE;
    struct addrinfo* list = nullptr;
    std::string bindHost = host.data.empty() ? "127.0.0.1" : host.data;
    int rc = ::getaddrinfo(bindHost.c_str(), std::to_string(port).c_str(), &hints, &list);
    if (rc != 0) {
        setErr("dns", "cannot resolve '" + bindHost + "': " + ::gai_strerror(rc));
        return -1;
    }
    std::string problem = "no address found";
    for (struct addrinfo* a = list; a; a = a->ai_next) {
        int s = ::socket(a->ai_family, a->ai_socktype, a->ai_protocol);
        if (s < 0) continue;
        int one = 1;
        ::setsockopt(s, SOL_SOCKET, SO_REUSEADDR, &one, sizeof one);
        ::fcntl(s, F_SETFD, FD_CLOEXEC);
        if (::bind(s, a->ai_addr, a->ai_addrlen) == 0 && ::listen(s, 128) == 0) {
            struct sockaddr_storage addr;
            socklen_t len = sizeof addr;
            ::getsockname(s, reinterpret_cast<struct sockaddr*>(&addr), &len);
            int actual = addr.ss_family == AF_INET6 ? ntohs(reinterpret_cast<struct sockaddr_in6*>(&addr)->sin6_port)
                                                    : ntohs(reinterpret_cast<struct sockaddr_in*>(&addr)->sin_port);
            ::freeaddrinfo(list);
            Server server;
            server.fd = s;
            server.port = actual;
            long long id = g_nextServer++;
            g_servers[id] = server;
            clearErr();
            return id;
        }
        problem = "cannot listen on '" + bindHost + ":" + std::to_string(port) + "': " + std::strerror(errno);
        ::close(s);
    }
    ::freeaddrinfo(list);
    setErr("connect", problem);
    return -1;
}

long long serverPort(long long id) {
    auto found = g_servers.find(id);
    if (found == g_servers.end()) kc::fatal("invalid server handle " + std::to_string(id));
    return found->second.port;
}

void stopServer(long long id) {
    auto found = g_servers.find(id);
    if (found == g_servers.end()) return;
    ::close(found->second.fd);
    g_servers.erase(found);
}

// Waits for the next request. Returns a request handle, 0 when timeoutMs passed with nothing
// to do (-1 waits forever), or -1 on error. Always answer with respond(), or call closeConnection().
long long acceptRequest(long long serverId, long long timeoutMs) {
    auto found = g_servers.find(serverId);
    if (found == g_servers.end()) kc::fatal("invalid server handle " + std::to_string(serverId));
    long long deadline = timeoutMs >= 0 ? nowMs() + timeoutMs : -1;
    while (true) {
        struct pollfd p = {found->second.fd, POLLIN, 0};
        long long left = deadline < 0 ? -1 : std::max<long long>(0, deadline - nowMs());
        int r = ::poll(&p, 1, left < 0 ? 1000 : static_cast<int>(std::min<long long>(left, 1000)));
        if (r < 0 && errno != EINTR) {
            setErr("io", std::string("poll failed: ") + std::strerror(errno));
            return -1;
        }
        if (r > 0) break;
        if (deadline >= 0 && nowMs() >= deadline) return 0;
    }
    struct sockaddr_storage addr;
    socklen_t len = sizeof addr;
    int fd = ::accept(found->second.fd, reinterpret_cast<struct sockaddr*>(&addr), &len);
    if (fd < 0) {
        setErr("io", std::string("accept failed: ") + std::strerror(errno));
        return -1;
    }
    ::fcntl(fd, F_SETFL, ::fcntl(fd, F_GETFL) | O_NONBLOCK);
    ::fcntl(fd, F_SETFD, FD_CLOEXEC);
    int one = 1;
    ::setsockopt(fd, IPPROTO_TCP, TCP_NODELAY, &one, sizeof one);
    auto in = std::make_unique<Incoming>();
    in->conn = std::make_unique<Conn>();
    in->conn->fd = fd;
    in->conn->deadline = nowMs() + 15000;  // a slow client cannot block the server for long
    char hostBuf[NI_MAXHOST] = "";
    ::getnameinfo(reinterpret_cast<struct sockaddr*>(&addr), len, hostBuf, sizeof hostBuf, nullptr, 0, NI_NUMERICHOST);
    in->client = hostBuf;

    Reader reader(*in->conn);
    std::string text;
    if (!reader.readHead(text, 1 << 20)) return -1;
    std::size_t eol = text.find("\r\n");
    std::string line = text.substr(0, eol);
    std::size_t s1 = line.find(' '), s2 = line.rfind(' ');
    if (s1 == std::string::npos || s2 == s1) {
        setErr("protocol", "malformed request line '" + line.substr(0, 60) + "'");
        return -1;
    }
    in->method = line.substr(0, s1);
    in->target = line.substr(s1 + 1, s2 - s1 - 1);
    in->version = line.substr(s2 + 1);
    std::size_t q = in->target.find('?');
    in->path = q == std::string::npos ? in->target : in->target.substr(0, q);
    in->query = q == std::string::npos ? "" : in->target.substr(q + 1);
    if (eol != std::string::npos && !parseHeaderBlock(text, eol + 2, in->headers)) return -1;
    if (lower(headerGet(in->headers, "Expect")) == "100-continue") in->conn->writeAll("HTTP/1.1 100 Continue\r\n\r\n");
    long long total = 0;
    auto sink = [&](const char* data, std::size_t size) -> bool {
        total += static_cast<long long>(size);
        if (total > (64LL << 20)) return setErr("limit", "the request body is larger than 64 MB");
        in->body.append(data, size);
        return true;
    };
    if (!readBody(reader, in->headers, true, false, sink)) return -1;
    in->conn->deadline = -1;
    long long id = g_nextIncoming++;
    g_incoming[id] = std::move(in);
    clearErr();
    return id;
}

kc::String requestMethod(long long id) { return kc::String(incomingFor(id).method); }
kc::String requestTarget(long long id) { return kc::String(incomingFor(id).target); }
kc::String requestPath(long long id) { return kc::String(decodeUrl(incomingFor(id).path, false)); }
kc::String requestQuery(long long id) { return kc::String(incomingFor(id).query); }
// Value of one query parameter, decoded ("" when missing).
kc::String requestParam(long long id, const kc::String& name) {
    const std::string& query = incomingFor(id).query;
    std::size_t pos = 0;
    while (pos <= query.size()) {
        std::size_t amp = query.find('&', pos);
        if (amp == std::string::npos) amp = query.size();
        std::string pair = query.substr(pos, amp - pos);
        std::size_t eq = pair.find('=');
        std::string key = decodeUrl(eq == std::string::npos ? pair : pair.substr(0, eq), true);
        if (key == name.data) return kc::String(eq == std::string::npos ? "" : decodeUrl(pair.substr(eq + 1), true));
        pos = amp + 1;
    }
    return kc::String("");
}
kc::String requestHeader(long long id, const kc::String& name) { return kc::String(headerGet(incomingFor(id).headers, name.data)); }
std::vector<kc::String> requestHeaders(long long id) {
    std::vector<kc::String> out;
    for (const auto& entry : incomingFor(id).headers) out.push_back(kc::String(entry.first + ": " + entry.second));
    return out;
}
kc::String requestBody(long long id) { return kc::String(incomingFor(id).body); }
kc::String clientAddress(long long id) { return kc::String(incomingFor(id).client); }

static const char* reasonPhrase(int status) {
    switch (status) {
        case 200: return "OK";
        case 201: return "Created";
        case 202: return "Accepted";
        case 204: return "No Content";
        case 301: return "Moved Permanently";
        case 302: return "Found";
        case 303: return "See Other";
        case 304: return "Not Modified";
        case 307: return "Temporary Redirect";
        case 308: return "Permanent Redirect";
        case 400: return "Bad Request";
        case 401: return "Unauthorized";
        case 403: return "Forbidden";
        case 404: return "Not Found";
        case 405: return "Method Not Allowed";
        case 408: return "Request Timeout";
        case 409: return "Conflict";
        case 410: return "Gone";
        case 413: return "Payload Too Large";
        case 415: return "Unsupported Media Type";
        case 418: return "I'm a teapot";
        case 422: return "Unprocessable Entity";
        case 429: return "Too Many Requests";
        case 500: return "Internal Server Error";
        case 501: return "Not Implemented";
        case 502: return "Bad Gateway";
        case 503: return "Service Unavailable";
        default: return status >= 200 && status < 300 ? "OK" : status >= 400 ? "Error" : "Status";
    }
}

// Sends the answer and closes the connection. headerLines are "Name: value" strings.
bool respond(long long id, long long status, const std::vector<kc::String>& headerLines, const kc::String& bodyText) {
    Incoming& in = incomingFor(id);
    if (status < 100 || status > 999) kc::fatal("network::respond: invalid status " + std::to_string(status));
    HeaderList list;
    for (const kc::String& line : headerLines) {
        std::string name, value;
        if (!parseHeaderLine(line.data, name, value)) {
            return setErr("protocol", "invalid header '" + line.data + "' (use \"Name: value\")");
        }
        list.emplace_back(name, value);
    }
    std::string out = "HTTP/1.1 " + std::to_string(status) + " " + reasonPhrase(static_cast<int>(status)) + "\r\n";
    for (const auto& h : list) out += h.first + ": " + h.second + "\r\n";
    if (!headerHas(list, "Server")) out += "Server: kitchen-network/1.0\r\n";
    if (!headerHas(list, "Content-Length") && status != 204 && status != 304) {
        out += "Content-Length: " + std::to_string(bodyText.data.size()) + "\r\n";
    }
    out += "Connection: close\r\n\r\n";
    if (in.method != "HEAD" && status != 204 && status != 304) out += bodyText.data;
    in.conn->deadline = nowMs() + 15000;
    bool ok = in.conn->writeAll(out);
    in.answered = true;
    g_incoming.erase(id);
    if (ok) clearErr();
    return ok;
}

void closeConnection(long long id) { g_incoming.erase(id); }

}  // namespace kc_sys_network
