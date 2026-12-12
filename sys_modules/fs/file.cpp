namespace kc_sys_fs {

namespace stdfs = std::filesystem;

inline stdfs::path to_path(const kc::String& text) {
    return stdfs::path(text.data);
}

inline std::string error_text(const std::error_code& error) {
    return error.message();
}

kc::String realPath(const kc::String& path) {
    std::error_code error;
    auto full = stdfs::weakly_canonical(to_path(path), error);
    if (error) return kc::String("");
    return kc::String(full.string());
}

bool isInside(const kc::String& base, const kc::String& path) {
    std::error_code error;
    auto root = stdfs::weakly_canonical(to_path(base), error);
    if (error) return false;
    auto target = stdfs::weakly_canonical(to_path(path), error);
    if (error) return false;
    auto relative = target.lexically_relative(root);
    return !relative.empty() && *relative.begin() != "..";
}

bool canRead(const kc::String& path) {
    std::ifstream stream(path.data, std::ios::binary);
    return static_cast<bool>(stream);
}

kc::String read(const kc::String& path) {
    std::ifstream stream(path.data, std::ios::binary);
    if (!stream) kc::fatal("cannot open '" + path.data + "' for reading");
    std::ostringstream buffer;
    buffer << stream.rdbuf();
    return kc::String(buffer.str());
}

kc::String readOr(const kc::String& path, const kc::String& fallback) {
    std::ifstream stream(path.data, std::ios::binary);
    if (!stream) return fallback;
    std::ostringstream buffer;
    buffer << stream.rdbuf();
    return kc::String(buffer.str());
}

void write(const kc::String& path, const kc::String& content) {
    std::ofstream stream(path.data, std::ios::binary | std::ios::trunc);
    if (!stream) kc::fatal("cannot open '" + path.data + "' for writing");
    stream << content.data;
}

void append(const kc::String& path, const kc::String& content) {
    std::ofstream stream(path.data, std::ios::binary | std::ios::app);
    if (!stream) kc::fatal("cannot open '" + path.data + "' for appending");
    stream << content.data;
}

std::vector<kc::String> lines(const kc::String& path) {
    std::ifstream stream(path.data);
    if (!stream) kc::fatal("cannot open '" + path.data + "' for reading");
    std::vector<kc::String> result;
    std::string line;
    while (std::getline(stream, line)) {
        if (!line.empty() && line.back() == '\r') line.pop_back();
        result.push_back(kc::String(line));
    }
    return result;
}

template <class V>
void writeLines(const kc::String& path, const V& items) {
    std::ofstream stream(path.data, std::ios::binary | std::ios::trunc);
    if (!stream) kc::fatal("cannot open '" + path.data + "' for writing");
    for (const auto& item : items) stream << kc::to_str(item).data << "\n";
}

bool exists(const kc::String& path) {
    std::error_code error;
    return stdfs::exists(to_path(path), error);
}

bool isFile(const kc::String& path) {
    std::error_code error;
    return stdfs::is_regular_file(to_path(path), error);
}

bool isDir(const kc::String& path) {
    std::error_code error;
    return stdfs::is_directory(to_path(path), error);
}

void remove(const kc::String& path) {
    std::error_code error;
    bool removed = stdfs::remove(to_path(path), error);
    if (error || !removed) kc::fatal("cannot remove '" + path.data + "'" + (error ? ": " + error_text(error) : ""));
}

long long removeAll(const kc::String& path) {
    std::error_code error;
    auto removed = stdfs::remove_all(to_path(path), error);
    if (error) kc::fatal("cannot remove '" + path.data + "': " + error_text(error));
    return static_cast<long long>(removed);
}

void makeDir(const kc::String& path) {
    std::error_code error;
    stdfs::create_directories(to_path(path), error);
    if (error) kc::fatal("cannot create directory '" + path.data + "': " + error_text(error));
}

std::vector<kc::String> list(const kc::String& path) {
    std::error_code error;
    std::vector<kc::String> result;
    stdfs::directory_iterator it(to_path(path), error);
    if (error) kc::fatal("cannot list '" + path.data + "': " + error_text(error));
    for (const auto& entry : it) result.push_back(kc::String(entry.path().filename().string()));
    std::sort(result.begin(), result.end());
    return result;
}

long long size(const kc::String& path) {
    std::error_code error;
    auto bytes = stdfs::file_size(to_path(path), error);
    if (error) kc::fatal("cannot get the size of '" + path.data + "': " + error_text(error));
    return static_cast<long long>(bytes);
}

void copy(const kc::String& from, const kc::String& to) {
    std::error_code error;
    stdfs::copy(to_path(from), to_path(to),
                stdfs::copy_options::overwrite_existing | stdfs::copy_options::recursive, error);
    if (error) kc::fatal("cannot copy '" + from.data + "' to '" + to.data + "': " + error_text(error));
}

void move(const kc::String& from, const kc::String& to) {
    std::error_code error;
    stdfs::rename(to_path(from), to_path(to), error);
    if (error) kc::fatal("cannot move '" + from.data + "' to '" + to.data + "': " + error_text(error));
}

kc::String name(const kc::String& path) {
    return kc::String(to_path(path).filename().string());
}

kc::String stem(const kc::String& path) {
    return kc::String(to_path(path).stem().string());
}

kc::String extension(const kc::String& path) {
    return kc::String(to_path(path).extension().string());
}

kc::String parent(const kc::String& path) {
    return kc::String(to_path(path).parent_path().string());
}

kc::String join(const kc::String& base, const kc::String& part) {
    return kc::String((to_path(base) / to_path(part)).string());
}

kc::String absolute(const kc::String& path) {
    std::error_code error;
    auto full = stdfs::absolute(to_path(path), error);
    if (error) kc::fatal("cannot resolve '" + path.data + "': " + error_text(error));
    return kc::String(full.lexically_normal().string());
}

kc::String cwd() {
    std::error_code error;
    auto here = stdfs::current_path(error);
    if (error) kc::fatal("cannot get the current directory: " + error_text(error));
    return kc::String(here.string());
}

kc::String tempDir() {
    std::error_code error;
    auto dir = stdfs::temp_directory_path(error);
    if (error) kc::fatal("cannot find the temporary directory: " + error_text(error));
    return kc::String(dir.string());
}

}  // namespace kc_sys_fs
