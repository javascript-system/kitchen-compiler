namespace kc_sys_cli {

void print(const kc::String& message) {
    std::cout << message.data;
    std::cout.flush();
}

void println(const kc::String& message) {
    std::cout << message.data << std::endl;
}

void eprint(const kc::String& message) {
    std::cerr << message.data;
    std::cerr.flush();
}

void eprintln(const kc::String& message) {
    std::cerr << message.data << std::endl;
}

kc::String input(const kc::String& prompt) {
    std::cout << prompt.data;
    std::cout.flush();
    std::string buffer;
    std::getline(std::cin, buffer);
    if (!buffer.empty() && buffer.back() == '\r') buffer.pop_back();
    return kc::String(buffer);
}

kc::String readLine() {
    std::string buffer;
    if (!std::getline(std::cin, buffer)) kc::fatal("end of input while reading a line");
    if (!buffer.empty() && buffer.back() == '\r') buffer.pop_back();
    return kc::String(buffer);
}

kc::String readAll() {
    std::ostringstream buffer;
    buffer << std::cin.rdbuf();
    return kc::String(buffer.str());
}

bool hasInput() {
    return std::cin.peek() != std::char_traits<char>::eof();
}

long long inputInt(const kc::String& prompt) {
    while (true) {
        std::cout << prompt.data;
        std::cout.flush();
        std::string line;
        if (!std::getline(std::cin, line)) {
            kc::fatal("end of input while reading an integer");
        }
        try {
            std::size_t used = 0;
            long long value = std::stoll(line, &used);
            if (used == line.size()) return value;
        } catch (...) {
        }
        std::cout << "Please enter a valid integer." << std::endl;
    }
}

double inputFloat(const kc::String& prompt) {
    while (true) {
        std::cout << prompt.data;
        std::cout.flush();
        std::string line;
        if (!std::getline(std::cin, line)) {
            kc::fatal("end of input while reading a number");
        }
        try {
            std::size_t used = 0;
            double value = std::stod(line, &used);
            if (used == line.size()) return value;
        } catch (...) {
        }
        std::cout << "Please enter a valid number." << std::endl;
    }
}

bool confirm(const kc::String& prompt) {
    while (true) {
        std::cout << prompt.data << " [y/n] ";
        std::cout.flush();
        std::string line;
        if (!std::getline(std::cin, line)) kc::fatal("end of input while waiting for a confirmation");
        std::string lower;
        for (char c : line) {
            if (c != ' ' && c != '\t' && c != '\r') lower += static_cast<char>(std::tolower(static_cast<unsigned char>(c)));
        }
        if (lower == "y" || lower == "yes" || lower == "s" || lower == "sim") return true;
        if (lower == "n" || lower == "no" || lower == "nao" || lower == "não") return false;
        std::cout << "Please answer y or n." << std::endl;
    }
}

template <class V>
long long choose(const kc::String& prompt, const V& options) {
    if (options.empty()) kc::fatal("cli::choose needs at least one option");
    while (true) {
        std::cout << prompt.data << std::endl;
        for (std::size_t i = 0; i < options.size(); ++i) {
            std::cout << "  " << (i + 1) << ") " << kc::to_str(options[i]).data << std::endl;
        }
        std::cout << "> ";
        std::cout.flush();
        std::string line;
        if (!std::getline(std::cin, line)) kc::fatal("end of input while choosing an option");
        try {
            std::size_t used = 0;
            long long value = std::stoll(line, &used);
            if (used == line.size() && value >= 1 && value <= static_cast<long long>(options.size())) return value - 1;
        } catch (...) {
        }
        std::cout << "Please enter a number between 1 and " << options.size() << "." << std::endl;
    }
}

void clear() {
    std::cout << "\033[2J\033[H";
    std::cout.flush();
}

void beep() {
    std::cout << "\a";
    std::cout.flush();
}

inline kc::String wrap(const kc::String& text, const char* code) {
    return kc::String(std::string("\033[") + code + "m" + text.data + "\033[0m");
}

kc::String bold(const kc::String& text) { return wrap(text, "1"); }
kc::String dim(const kc::String& text) { return wrap(text, "2"); }
kc::String underline(const kc::String& text) { return wrap(text, "4"); }
kc::String red(const kc::String& text) { return wrap(text, "31"); }
kc::String green(const kc::String& text) { return wrap(text, "32"); }
kc::String yellow(const kc::String& text) { return wrap(text, "33"); }
kc::String blue(const kc::String& text) { return wrap(text, "34"); }
kc::String magenta(const kc::String& text) { return wrap(text, "35"); }
kc::String cyan(const kc::String& text) { return wrap(text, "36"); }
kc::String gray(const kc::String& text) { return wrap(text, "90"); }

kc::String progress(long long current, long long total, long long width) {
    if (total <= 0) kc::fatal("cli::progress needs a positive total");
    if (width < 1) kc::fatal("cli::progress needs a positive width");
    if (current < 0) current = 0;
    if (current > total) current = total;
    long long filled = current * width / total;
    long long percent = current * 100 / total;
    std::string bar = "[" + std::string(static_cast<std::size_t>(filled), '#') +
                      std::string(static_cast<std::size_t>(width - filled), '-') + "] " + std::to_string(percent) + "%";
    return kc::String(bar);
}

}  // namespace kc_sys_cli
