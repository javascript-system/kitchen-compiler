namespace kc_sys_buffer {

namespace fs = std::filesystem;

// A "buffer" in Kitchen is a String that holds raw bytes. Kitchen Strings are binary
// safe (they can contain 0 bytes), so every function here works on any byte sequence,
// not only on text.
//
// Error model: problems with the outside world (missing file, no permission, bad
// hex or base64 text) never stop the program. The call returns -1 / false / "" and
// lastError() says why; isValid() tells an empty result from a failed one. Programming
// mistakes (index out of range, negative size, closed file handle) stop the program
// with a runtime error, like an out-of-range index does.

static std::string g_error;
static bool g_ok = true;

static void clearErr() {
    g_error.clear();
    g_ok = true;
}
static bool fail(const std::string& message) {
    g_error = message;
    g_ok = false;
    return false;
}
static bool failEc(const std::string& what, const std::error_code& ec) {
    return fail(what + ": " + ec.message());
}

kc::String lastError() { return kc::String(g_error); }
void clearError() { clearErr(); }
// True when the last call succeeded. Use it to tell an empty result from a failure.
bool isValid() { return g_ok; }

// ---- whole files ------------------------------------------------------------------

kc::String readFile(const kc::String& path) {
    std::ifstream file(path.data, std::ios::binary);
    if (!file) {
        fail("cannot open '" + path.data + "' for reading");
        return kc::String("");
    }
    std::string data;
    file.seekg(0, std::ios::end);
    std::streamoff size = file.tellg();
    if (size > 0) {
        file.seekg(0, std::ios::beg);
        data.resize(static_cast<std::size_t>(size));
        file.read(&data[0], size);
        data.resize(static_cast<std::size_t>(file.gcount()));
    } else {
        // Size unknown (pipes, /proc files): read until the end.
        file.clear();
        file.seekg(0, std::ios::beg);
        std::ostringstream all;
        all << file.rdbuf();
        data = all.str();
    }
    clearErr();
    return kc::String(std::move(data));
}

static bool writeMode(const kc::String& path, const kc::String& data, std::ios::openmode mode) {
    std::ofstream file(path.data, std::ios::binary | mode);
    if (!file) return fail("cannot open '" + path.data + "' for writing");
    file.write(data.data.data(), static_cast<std::streamsize>(data.data.size()));
    file.flush();
    if (!file) return fail("error while writing '" + path.data + "'");
    clearErr();
    return true;
}

bool writeFile(const kc::String& path, const kc::String& data) { return writeMode(path, data, std::ios::trunc); }
bool appendFile(const kc::String& path, const kc::String& data) { return writeMode(path, data, std::ios::app); }

kc::String readRange(const kc::String& path, long long offset, long long length) {
    if (offset < 0 || length < 0) kc::fatal("buffer::readRange needs a non-negative offset and length");
    std::ifstream file(path.data, std::ios::binary);
    if (!file) {
        fail("cannot open '" + path.data + "' for reading");
        return kc::String("");
    }
    file.seekg(offset, std::ios::beg);
    std::string data(static_cast<std::size_t>(length), '\0');
    file.read(&data[0], length);
    data.resize(static_cast<std::size_t>(file.gcount()));
    clearErr();
    return kc::String(std::move(data));
}

// Writes bytes at a position without touching the rest. Creates the file when missing
// and pads with zeros when offset is past the end.
bool writeAt(const kc::String& path, long long offset, const kc::String& data) {
    if (offset < 0) kc::fatal("buffer::writeAt needs a non-negative offset");
    std::fstream file(path.data, std::ios::in | std::ios::out | std::ios::binary);
    if (!file) {
        std::ofstream create(path.data, std::ios::binary | std::ios::app);
        if (!create) return fail("cannot open '" + path.data + "' for writing");
        create.close();
        file.open(path.data, std::ios::in | std::ios::out | std::ios::binary);
        if (!file) return fail("cannot open '" + path.data + "' for writing");
    }
    file.seekg(0, std::ios::end);
    long long size = file.tellg();
    file.clear();
    if (offset > size) {
        file.seekp(0, std::ios::end);
        std::string pad(static_cast<std::size_t>(offset - size), '\0');
        file.write(pad.data(), static_cast<std::streamsize>(pad.size()));
    }
    file.seekp(offset, std::ios::beg);
    file.write(data.data.data(), static_cast<std::streamsize>(data.data.size()));
    file.flush();
    if (!file) return fail("error while writing '" + path.data + "'");
    clearErr();
    return true;
}

bool truncateFile(const kc::String& path, long long size) {
    if (size < 0) kc::fatal("buffer::truncateFile needs a non-negative size");
    std::error_code ec;
    fs::resize_file(path.data, static_cast<std::uintmax_t>(size), ec);
    if (ec) return failEc("cannot resize '" + path.data + "'", ec);
    clearErr();
    return true;
}

long long fileSize(const kc::String& path) {
    std::error_code ec;
    auto size = fs::file_size(path.data, ec);
    if (ec) {
        failEc("cannot get the size of '" + path.data + "'", ec);
        return -1;
    }
    clearErr();
    return static_cast<long long>(size);
}

// ---- open files (random access) --------------------------------------------------------

struct Handle {
    std::fstream file;
    std::string path;
};

static std::map<long long, std::unique_ptr<Handle>> g_files;
static long long g_nextFile = 1;

static Handle& handleFor(long long id) {
    auto found = g_files.find(id);
    if (found == g_files.end()) kc::fatal("invalid or closed file handle " + std::to_string(id));
    return *found->second;
}

// Modes: "r" read, "w" write (truncate), "a" append, "r+" read/write existing,
// "w+" read/write (truncate), "a+" read/append. Always binary.
long long open(const kc::String& path, const kc::String& mode) {
    std::ios::openmode flags = std::ios::binary;
    const std::string& m = mode.data;
    if (m == "r") flags |= std::ios::in;
    else if (m == "w") flags |= std::ios::out | std::ios::trunc;
    else if (m == "a") flags |= std::ios::out | std::ios::app;
    else if (m == "r+") flags |= std::ios::in | std::ios::out;
    else if (m == "w+") flags |= std::ios::in | std::ios::out | std::ios::trunc;
    else if (m == "a+") flags |= std::ios::in | std::ios::out | std::ios::app;
    else {
        fail("unknown open mode '" + m + "' (use r, w, a, r+, w+ or a+)");
        return -1;
    }
    auto handle = std::make_unique<Handle>();
    handle->file.open(path.data, flags);
    if (!handle->file) {
        fail("cannot open '" + path.data + "' with mode '" + m + "'");
        return -1;
    }
    handle->path = path.data;
    long long id = g_nextFile++;
    g_files[id] = std::move(handle);
    clearErr();
    return id;
}

bool close(long long id) {
    auto found = g_files.find(id);
    if (found == g_files.end()) return false;
    found->second->file.close();
    g_files.erase(found);
    return true;
}

bool isOpen(long long id) { return g_files.count(id) > 0; }

kc::String read(long long id, long long count) {
    if (count < 0) kc::fatal("buffer::read needs a non-negative count");
    Handle& h = handleFor(id);
    std::string data(static_cast<std::size_t>(count), '\0');
    h.file.read(&data[0], count);
    data.resize(static_cast<std::size_t>(h.file.gcount()));
    if (h.file.eof()) h.file.clear(std::ios::eofbit);  // keep eof visible, allow seek
    else if (h.file.fail()) h.file.clear();
    return kc::String(std::move(data));
}

// Reads up to the next newline (not included; a trailing \r is dropped).
kc::String readLine(long long id) {
    Handle& h = handleFor(id);
    std::string line;
    std::getline(h.file, line);
    if (!line.empty() && line.back() == '\r') line.pop_back();
    if (h.file.fail() && !h.file.eof()) h.file.clear();
    return kc::String(std::move(line));
}

long long write(long long id, const kc::String& data) {
    Handle& h = handleFor(id);
    h.file.clear(h.file.rdstate() & ~std::ios::eofbit);
    h.file.write(data.data.data(), static_cast<std::streamsize>(data.data.size()));
    if (!h.file) {
        h.file.clear();
        fail("error while writing '" + h.path + "'");
        return -1;
    }
    clearErr();
    return static_cast<long long>(data.data.size());
}

// whence: 0 = from the start, 1 = from the current position, 2 = from the end.
bool seek(long long id, long long offset, long long whence) {
    Handle& h = handleFor(id);
    std::ios::seekdir dir = whence == 0 ? std::ios::beg : whence == 1 ? std::ios::cur : std::ios::end;
    if (whence < 0 || whence > 2) kc::fatal("buffer::seek whence must be 0, 1 or 2");
    h.file.clear();
    h.file.seekg(offset, dir);
    h.file.seekp(offset, dir);
    if (!h.file) {
        h.file.clear();
        return fail("cannot seek in '" + h.path + "'");
    }
    clearErr();
    return true;
}

long long tell(long long id) {
    Handle& h = handleFor(id);
    std::streamoff pos = h.file.tellg();
    if (pos < 0) {
        h.file.clear();
        pos = h.file.tellg();
    }
    return static_cast<long long>(pos);
}

bool flush(long long id) {
    Handle& h = handleFor(id);
    h.file.flush();
    return static_cast<bool>(h.file);
}

bool atEnd(long long id) {
    Handle& h = handleFor(id);
    if (h.file.eof()) return true;
    return h.file.peek() == std::char_traits<char>::eof() && (h.file.clear(), true);
}

long long sizeOf(long long id) {
    Handle& h = handleFor(id);
    h.file.flush();
    std::error_code ec;
    auto size = fs::file_size(h.path, ec);
    return ec ? -1 : static_cast<long long>(size);
}

bool truncate(long long id, long long size) {
    if (size < 0) kc::fatal("buffer::truncate needs a non-negative size");
    Handle& h = handleFor(id);
    h.file.flush();
    std::error_code ec;
    fs::resize_file(h.path, static_cast<std::uintmax_t>(size), ec);
    if (ec) return failEc("cannot resize '" + h.path + "'", ec);
    h.file.clear();
    clearErr();
    return true;
}

// ---- file system -----------------------------------------------------------------------

bool exists(const kc::String& path) {
    std::error_code ec;
    return fs::exists(fs::symlink_status(path.data, ec));
}
bool isFile(const kc::String& path) {
    std::error_code ec;
    return fs::is_regular_file(path.data, ec);
}
bool isDir(const kc::String& path) {
    std::error_code ec;
    return fs::is_directory(path.data, ec);
}

// Removes a file or an empty directory. Returns false when it does not exist.
bool remove(const kc::String& path) {
    std::error_code ec;
    bool removed = fs::remove(path.data, ec);
    if (ec) return failEc("cannot remove '" + path.data + "'", ec);
    if (!removed) return fail("'" + path.data + "' does not exist");
    clearErr();
    return true;
}

// Removes a file or a whole directory tree. Returns how many entries were deleted (-1 on error).
long long removeAll(const kc::String& path) {
    std::error_code ec;
    auto count = fs::remove_all(path.data, ec);
    if (ec) {
        failEc("cannot remove '" + path.data + "'", ec);
        return -1;
    }
    clearErr();
    return static_cast<long long>(count);
}

bool rename(const kc::String& from, const kc::String& to) {
    std::error_code ec;
    fs::rename(from.data, to.data, ec);
    if (ec) return failEc("cannot rename '" + from.data + "' to '" + to.data + "'", ec);
    clearErr();
    return true;
}

// Copies a file or a whole directory tree. With overwrite = false an existing target is an error.
bool copy(const kc::String& from, const kc::String& to, bool overwrite) {
    std::error_code ec;
    fs::copy_options options = fs::copy_options::recursive;
    options |= overwrite ? fs::copy_options::overwrite_existing : fs::copy_options::none;
    fs::copy(from.data, to.data, options, ec);
    if (ec) return failEc("cannot copy '" + from.data + "' to '" + to.data + "'", ec);
    clearErr();
    return true;
}

// Creates the directory and every missing parent. Succeeds when it already exists.
bool makeDir(const kc::String& path) {
    std::error_code ec;
    fs::create_directories(path.data, ec);
    if (ec) return failEc("cannot create directory '" + path.data + "'", ec);
    clearErr();
    return true;
}

// Names (not paths) of the entries inside a directory, sorted.
std::vector<kc::String> listDir(const kc::String& path) {
    std::vector<std::string> names;
    std::error_code ec;
    fs::directory_iterator it(path.data, ec), end;
    if (ec) {
        failEc("cannot list '" + path.data + "'", ec);
        return {};
    }
    for (; it != end; it.increment(ec)) {
        if (ec) break;
        names.push_back(it->path().filename().string());
    }
    std::sort(names.begin(), names.end());
    std::vector<kc::String> out;
    for (const std::string& n : names) out.push_back(kc::String(n));
    clearErr();
    return out;
}

// Every file and directory below a directory, as paths relative to it, sorted.
std::vector<kc::String> walkDir(const kc::String& path) {
    std::vector<std::string> names;
    std::error_code ec;
    fs::recursive_directory_iterator it(path.data, ec), end;
    if (ec) {
        failEc("cannot walk '" + path.data + "'", ec);
        return {};
    }
    for (; it != end; it.increment(ec)) {
        if (ec) break;
        names.push_back(it->path().lexically_relative(path.data).generic_string());
    }
    std::sort(names.begin(), names.end());
    std::vector<kc::String> out;
    for (const std::string& n : names) out.push_back(kc::String(n));
    clearErr();
    return out;
}

static std::string randomName(const std::string& prefix) {
    static std::mt19937_64 engine{std::random_device{}()};
    static const char alphabet[] = "abcdefghijklmnopqrstuvwxyz0123456789";
    std::string name = prefix;
    for (int i = 0; i < 10; ++i) name += alphabet[engine() % (sizeof alphabet - 1)];
    return name;
}

// A path inside the temp directory that does not exist yet. Nothing is created.
kc::String tempPath(const kc::String& prefix) {
    std::error_code ec;
    fs::path base = fs::temp_directory_path(ec);
    if (ec) base = ".";
    return kc::String((base / randomName(prefix.data)).string());
}

kc::String makeTempFile(const kc::String& prefix) {
    for (int attempt = 0; attempt < 20; ++attempt) {
        std::string path = tempPath(prefix).data;
        if (fs::exists(path)) continue;
        std::ofstream file(path, std::ios::binary);
        if (file) {
            clearErr();
            return kc::String(path);
        }
    }
    fail("cannot create a temporary file");
    return kc::String("");
}

kc::String makeTempDir(const kc::String& prefix) {
    for (int attempt = 0; attempt < 20; ++attempt) {
        std::string path = tempPath(prefix).data;
        std::error_code ec;
        if (fs::create_directory(path, ec) && !ec) {
            clearErr();
            return kc::String(path);
        }
    }
    fail("cannot create a temporary directory");
    return kc::String("");
}

kc::String absolutePath(const kc::String& path) {
    std::error_code ec;
    fs::path result = fs::absolute(path.data, ec);
    if (ec) {
        failEc("cannot resolve '" + path.data + "'", ec);
        return kc::String("");
    }
    clearErr();
    return kc::String(result.lexically_normal().string());
}

kc::String normalizePath(const kc::String& path) { return kc::String(fs::path(path.data).lexically_normal().generic_string()); }

// Last change time as seconds since 1970, or -1 when the file does not exist.
long long modifiedTime(const kc::String& path) {
    std::error_code ec;
    auto stamp = fs::last_write_time(path.data, ec);
    if (ec) {
        failEc("cannot get the time of '" + path.data + "'", ec);
        return -1;
    }
    auto converted = std::chrono::system_clock::now() + (stamp - fs::file_time_type::clock::now());
    clearErr();
    return std::chrono::duration_cast<std::chrono::seconds>(converted.time_since_epoch()).count();
}

// Unix permission bits (for example 420 is 0644), or -1 on error.
long long permissions(const kc::String& path) {
    std::error_code ec;
    auto status = fs::status(path.data, ec);
    if (ec) {
        failEc("cannot get the permissions of '" + path.data + "'", ec);
        return -1;
    }
    clearErr();
    return static_cast<long long>(static_cast<unsigned>(status.permissions()) & 07777u);
}

bool setPermissions(const kc::String& path, long long mode) {
    std::error_code ec;
    fs::permissions(path.data, static_cast<fs::perms>(mode & 07777), fs::perm_options::replace, ec);
    if (ec) return failEc("cannot change the permissions of '" + path.data + "'", ec);
    clearErr();
    return true;
}

kc::String joinPath(const std::vector<kc::String>& parts) {
    fs::path result;
    for (const kc::String& part : parts) result /= part.data;
    return kc::String(result.generic_string());
}
kc::String fileName(const kc::String& path) { return kc::String(fs::path(path.data).filename().generic_string()); }
kc::String fileStem(const kc::String& path) { return kc::String(fs::path(path.data).stem().generic_string()); }
kc::String extension(const kc::String& path) { return kc::String(fs::path(path.data).extension().generic_string()); }
kc::String parentPath(const kc::String& path) { return kc::String(fs::path(path.data).parent_path().generic_string()); }

// ---- bytes ------------------------------------------------------------------------------

static void needRange(const kc::String& data, long long offset, long long length, const char* who) {
    if (offset < 0 || length < 0 || static_cast<unsigned long long>(offset) + static_cast<unsigned long long>(length) >
                                        static_cast<unsigned long long>(data.data.size())) {
        kc::fatal(std::string("buffer::") + who + ": range " + std::to_string(offset) + "+" + std::to_string(length) +
                  " is out of range for " + std::to_string(data.data.size()) + " bytes");
    }
}

kc::String fromBytes(const std::vector<long long>& values) {
    std::string out;
    out.reserve(values.size());
    for (long long v : values) {
        if (v < 0 || v > 255) kc::fatal("buffer::fromBytes: " + std::to_string(v) + " is not a byte (0 to 255)");
        out += static_cast<char>(v);
    }
    return kc::String(std::move(out));
}

std::vector<long long> toBytes(const kc::String& data) {
    std::vector<long long> out;
    out.reserve(data.data.size());
    for (unsigned char c : data.data) out.push_back(c);
    return out;
}

kc::String zeros(long long count) {
    if (count < 0) kc::fatal("buffer::zeros needs a non-negative count");
    return kc::String(std::string(static_cast<std::size_t>(count), '\0'));
}

kc::String repeatByte(long long value, long long count) {
    if (count < 0) kc::fatal("buffer::repeatByte needs a non-negative count");
    if (value < 0 || value > 255) kc::fatal("buffer::repeatByte: " + std::to_string(value) + " is not a byte");
    return kc::String(std::string(static_cast<std::size_t>(count), static_cast<char>(value)));
}

long long byteLength(const kc::String& data) { return static_cast<long long>(data.data.size()); }

long long byteAt(const kc::String& data, long long index) {
    needRange(data, index, 1, "byteAt");
    return static_cast<unsigned char>(data.data[static_cast<std::size_t>(index)]);
}

void setByte(kc::String& data, long long index, long long value) {
    needRange(data, index, 1, "setByte");
    if (value < 0 || value > 255) kc::fatal("buffer::setByte: " + std::to_string(value) + " is not a byte");
    data.data[static_cast<std::size_t>(index)] = static_cast<char>(value);
}

// length is cut at the end of the data, so slice(data, 4, 1000000) is "everything from 4".
kc::String slice(const kc::String& data, long long start, long long length) {
    if (start < 0 || length < 0 || static_cast<unsigned long long>(start) > data.data.size()) {
        kc::fatal("buffer::slice: start " + std::to_string(start) + " is out of range for " +
                  std::to_string(data.data.size()) + " bytes");
    }
    return kc::String(data.data.substr(static_cast<std::size_t>(start), static_cast<std::size_t>(length)));
}

long long find(const kc::String& data, const kc::String& needle, long long from) {
    if (from < 0) kc::fatal("buffer::find needs a non-negative start");
    std::size_t at = data.data.find(needle.data, static_cast<std::size_t>(from));
    return at == std::string::npos ? -1 : static_cast<long long>(at);
}

long long compare(const kc::String& a, const kc::String& b) {
    int c = a.data.compare(b.data);
    return c < 0 ? -1 : c > 0 ? 1 : 0;
}

kc::String reverseBytes(const kc::String& data) { return kc::String(std::string(data.data.rbegin(), data.data.rend())); }

kc::String xorBytes(const kc::String& data, const kc::String& key) {
    if (key.data.empty()) kc::fatal("buffer::xorBytes needs a non-empty key");
    std::string out = data.data;
    for (std::size_t i = 0; i < out.size(); ++i) out[i] = static_cast<char>(out[i] ^ key.data[i % key.data.size()]);
    return kc::String(std::move(out));
}

void insertBytes(kc::String& data, long long offset, const kc::String& bytes) {
    if (offset < 0 || static_cast<unsigned long long>(offset) > data.data.size()) {
        kc::fatal("buffer::insertBytes: offset " + std::to_string(offset) + " is out of range");
    }
    data.data.insert(static_cast<std::size_t>(offset), bytes.data);
}

void eraseBytes(kc::String& data, long long offset, long long count) {
    needRange(data, offset, count, "eraseBytes");
    data.data.erase(static_cast<std::size_t>(offset), static_cast<std::size_t>(count));
}

// Replaces bytes in place; the data keeps its size.
void overwrite(kc::String& data, long long offset, const kc::String& bytes) {
    needRange(data, offset, static_cast<long long>(bytes.data.size()), "overwrite");
    data.data.replace(static_cast<std::size_t>(offset), bytes.data.size(), bytes.data);
}

void resize(kc::String& data, long long size, long long fill) {
    if (size < 0) kc::fatal("buffer::resize needs a non-negative size");
    if (fill < 0 || fill > 255) kc::fatal("buffer::resize: " + std::to_string(fill) + " is not a byte");
    data.data.resize(static_cast<std::size_t>(size), static_cast<char>(fill));
}

// ---- numbers ----------------------------------------------------------------------------

static void needWidth(long long size, const char* who) {
    if (size < 1 || size > 8) kc::fatal(std::string("buffer::") + who + ": size must be between 1 and 8 bytes");
}

static unsigned long long loadUnsigned(const kc::String& data, long long offset, long long size, bool big) {
    unsigned long long value = 0;
    for (long long i = 0; i < size; ++i) {
        unsigned char b = static_cast<unsigned char>(data.data[static_cast<std::size_t>(offset + (big ? i : size - 1 - i))]);
        value = (value << 8) | b;
    }
    return value;
}

static void storeUnsigned(std::string& out, std::size_t offset, long long size, bool big, unsigned long long value) {
    for (long long i = 0; i < size; ++i) {
        unsigned char b = static_cast<unsigned char>((value >> (8 * i)) & 0xFF);
        out[offset + static_cast<std::size_t>(big ? size - 1 - i : i)] = static_cast<char>(b);
    }
}

// Unsigned integer of 1 to 8 bytes. Values above 2^63 wrap into negative Ints (Int is signed).
long long readUInt(const kc::String& data, long long offset, long long size, bool bigEndian) {
    needWidth(size, "readUInt");
    needRange(data, offset, size, "readUInt");
    return static_cast<long long>(loadUnsigned(data, offset, size, bigEndian));
}

long long readInt(const kc::String& data, long long offset, long long size, bool bigEndian) {
    needWidth(size, "readInt");
    needRange(data, offset, size, "readInt");
    unsigned long long raw = loadUnsigned(data, offset, size, bigEndian);
    if (size < 8 && (raw & (1ULL << (size * 8 - 1)))) raw |= ~0ULL << (size * 8);
    return static_cast<long long>(raw);
}

void writeUInt(kc::String& data, long long offset, long long size, long long value, bool bigEndian) {
    needWidth(size, "writeUInt");
    needRange(data, offset, size, "writeUInt");
    storeUnsigned(data.data, static_cast<std::size_t>(offset), size, bigEndian, static_cast<unsigned long long>(value));
}

kc::String packUInt(long long value, long long size, bool bigEndian) {
    needWidth(size, "packUInt");
    std::string out(static_cast<std::size_t>(size), '\0');
    storeUnsigned(out, 0, size, bigEndian, static_cast<unsigned long long>(value));
    return kc::String(std::move(out));
}

// size is 4 (float) or 8 (double).
double readFloat(const kc::String& data, long long offset, long long size, bool bigEndian) {
    if (size != 4 && size != 8) kc::fatal("buffer::readFloat: size must be 4 or 8");
    needRange(data, offset, size, "readFloat");
    unsigned long long raw = loadUnsigned(data, offset, size, bigEndian);
    if (size == 4) {
        std::uint32_t bits = static_cast<std::uint32_t>(raw);
        float value;
        std::memcpy(&value, &bits, sizeof value);
        return value;
    }
    double value;
    std::memcpy(&value, &raw, sizeof value);
    return value;
}

static unsigned long long floatBits(double value, long long size) {
    if (size != 4 && size != 8) kc::fatal("buffer: float size must be 4 or 8");
    if (size == 4) {
        float narrow = static_cast<float>(value);
        std::uint32_t bits;
        std::memcpy(&bits, &narrow, sizeof bits);
        return bits;
    }
    unsigned long long bits;
    std::memcpy(&bits, &value, sizeof bits);
    return bits;
}

void writeFloat(kc::String& data, long long offset, long long size, double value, bool bigEndian) {
    unsigned long long bits = floatBits(value, size);
    needRange(data, offset, size, "writeFloat");
    storeUnsigned(data.data, static_cast<std::size_t>(offset), size, bigEndian, bits);
}

kc::String packFloat(double value, long long size, bool bigEndian) {
    unsigned long long bits = floatBits(value, size);
    std::string out(static_cast<std::size_t>(size), '\0');
    storeUnsigned(out, 0, size, bigEndian, bits);
    return kc::String(std::move(out));
}

// ---- encodings --------------------------------------------------------------------------

kc::String toHex(const kc::String& data, bool upper) {
    const char* digits = upper ? "0123456789ABCDEF" : "0123456789abcdef";
    std::string out;
    out.reserve(data.data.size() * 2);
    for (unsigned char c : data.data) {
        out += digits[c >> 4];
        out += digits[c & 15];
    }
    return kc::String(std::move(out));
}

static int hexValue(char c) {
    if (c >= '0' && c <= '9') return c - '0';
    if (c >= 'a' && c <= 'f') return c - 'a' + 10;
    if (c >= 'A' && c <= 'F') return c - 'A' + 10;
    return -1;
}

// Spaces, tabs, newlines and ':' between bytes are ignored.
kc::String fromHex(const kc::String& text) {
    std::string digits;
    for (char c : text.data) {
        if (c == ' ' || c == '\t' || c == '\n' || c == '\r' || c == ':') continue;
        if (hexValue(c) < 0) {
            fail(std::string("invalid hex digit '") + c + "'");
            return kc::String("");
        }
        digits += c;
    }
    if (digits.size() % 2 != 0) {
        fail("hex text must have an even number of digits");
        return kc::String("");
    }
    std::string out;
    for (std::size_t i = 0; i < digits.size(); i += 2) {
        out += static_cast<char>(hexValue(digits[i]) * 16 + hexValue(digits[i + 1]));
    }
    clearErr();
    return kc::String(std::move(out));
}

kc::String toBase64(const kc::String& data, bool urlSafe) {
    const char* table = urlSafe ? "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_"
                                : "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    std::string out;
    const std::string& in = data.data;
    std::size_t i = 0;
    for (; i + 2 < in.size(); i += 3) {
        unsigned v = (static_cast<unsigned char>(in[i]) << 16) | (static_cast<unsigned char>(in[i + 1]) << 8) |
                     static_cast<unsigned char>(in[i + 2]);
        out += table[v >> 18];
        out += table[(v >> 12) & 63];
        out += table[(v >> 6) & 63];
        out += table[v & 63];
    }
    if (i + 1 == in.size()) {
        unsigned v = static_cast<unsigned char>(in[i]) << 16;
        out += table[v >> 18];
        out += table[(v >> 12) & 63];
        if (!urlSafe) out += "==";
    } else if (i + 2 == in.size()) {
        unsigned v = (static_cast<unsigned char>(in[i]) << 16) | (static_cast<unsigned char>(in[i + 1]) << 8);
        out += table[v >> 18];
        out += table[(v >> 12) & 63];
        out += table[(v >> 6) & 63];
        if (!urlSafe) out += '=';
    }
    return kc::String(std::move(out));
}

// Accepts the normal and the URL-safe alphabet, with or without padding.
kc::String fromBase64(const kc::String& text) {
    std::string out;
    unsigned buffer = 0;
    int bits = 0;
    for (char c : text.data) {
        if (c == '=' || c == ' ' || c == '\n' || c == '\r' || c == '\t') continue;
        int v;
        if (c >= 'A' && c <= 'Z') v = c - 'A';
        else if (c >= 'a' && c <= 'z') v = c - 'a' + 26;
        else if (c >= '0' && c <= '9') v = c - '0' + 52;
        else if (c == '+' || c == '-') v = 62;
        else if (c == '/' || c == '_') v = 63;
        else {
            fail(std::string("invalid base64 character '") + c + "'");
            return kc::String("");
        }
        buffer = (buffer << 6) | static_cast<unsigned>(v);
        bits += 6;
        if (bits >= 8) {
            bits -= 8;
            out += static_cast<char>((buffer >> bits) & 0xFF);
        }
    }
    clearErr();
    return kc::String(std::move(out));
}

long long crc32(const kc::String& data) {
    static std::uint32_t table[256];
    static bool ready = false;
    if (!ready) {
        for (std::uint32_t i = 0; i < 256; ++i) {
            std::uint32_t c = i;
            for (int k = 0; k < 8; ++k) c = (c & 1) ? 0xEDB88320u ^ (c >> 1) : c >> 1;
            table[i] = c;
        }
        ready = true;
    }
    std::uint32_t crc = 0xFFFFFFFFu;
    for (unsigned char b : data.data) crc = table[(crc ^ b) & 0xFF] ^ (crc >> 8);
    return static_cast<long long>(crc ^ 0xFFFFFFFFu);
}

// Classic hex dump: offset, hex bytes and an ASCII column, `width` bytes per line.
kc::String hexDump(const kc::String& data, long long width) {
    if (width < 1) kc::fatal("buffer::hexDump needs a positive width");
    std::ostringstream out;
    const std::string& in = data.data;
    for (std::size_t line = 0; line < in.size(); line += static_cast<std::size_t>(width)) {
        out << std::hex << std::setfill('0') << std::setw(8) << line << "  ";
        for (long long i = 0; i < width; ++i) {
            std::size_t at = line + static_cast<std::size_t>(i);
            if (at < in.size()) out << std::setw(2) << static_cast<int>(static_cast<unsigned char>(in[at])) << ' ';
            else out << "   ";
        }
        out << " |";
        for (long long i = 0; i < width && line + static_cast<std::size_t>(i) < in.size(); ++i) {
            unsigned char c = static_cast<unsigned char>(in[line + static_cast<std::size_t>(i)]);
            out << (c >= 32 && c < 127 ? static_cast<char>(c) : '.');
        }
        out << "|\n";
    }
    return kc::String(out.str());
}

bool isUtf8(const kc::String& data) {
    const std::string& s = data.data;
    std::size_t i = 0;
    while (i < s.size()) {
        unsigned char c = static_cast<unsigned char>(s[i]);
        int extra;
        unsigned cp;
        if (c < 0x80) { ++i; continue; }
        else if ((c & 0xE0) == 0xC0) { extra = 1; cp = c & 0x1F; }
        else if ((c & 0xF0) == 0xE0) { extra = 2; cp = c & 0x0F; }
        else if ((c & 0xF8) == 0xF0) { extra = 3; cp = c & 0x07; }
        else return false;
        if (i + static_cast<std::size_t>(extra) >= s.size()) return false;
        for (int k = 1; k <= extra; ++k) {
            unsigned char n = static_cast<unsigned char>(s[i + static_cast<std::size_t>(k)]);
            if ((n & 0xC0) != 0x80) return false;
            cp = (cp << 6) | (n & 0x3F);
        }
        if ((extra == 1 && cp < 0x80) || (extra == 2 && cp < 0x800) || (extra == 3 && cp < 0x10000)) return false;
        if (cp > 0x10FFFF || (cp >= 0xD800 && cp <= 0xDFFF)) return false;
        i += static_cast<std::size_t>(extra) + 1;
    }
    return true;
}

}  // namespace kc_sys_buffer
