namespace kc_sys_encoding {

kc::String base64Encode(const kc::String& text) {
    static const char table[] = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    std::string out;
    const std::string& in = text.data;
    std::size_t i = 0;
    while (i + 2 < in.size()) {
        unsigned int n = (static_cast<unsigned char>(in[i]) << 16) | (static_cast<unsigned char>(in[i + 1]) << 8) |
                         static_cast<unsigned char>(in[i + 2]);
        out += table[(n >> 18) & 63]; out += table[(n >> 12) & 63]; out += table[(n >> 6) & 63]; out += table[n & 63];
        i += 3;
    }
    if (i + 1 == in.size()) {
        unsigned int n = static_cast<unsigned char>(in[i]) << 16;
        out += table[(n >> 18) & 63]; out += table[(n >> 12) & 63]; out += "==";
    } else if (i + 2 == in.size()) {
        unsigned int n = (static_cast<unsigned char>(in[i]) << 16) | (static_cast<unsigned char>(in[i + 1]) << 8);
        out += table[(n >> 18) & 63]; out += table[(n >> 12) & 63]; out += table[(n >> 6) & 63]; out += '=';
    }
    return kc::String(out);
}

kc::String base64Decode(const kc::String& text) {
    std::string out;
    unsigned int buffer = 0;
    int bits = 0;
    for (char c : text.data) {
        int value;
        if (c >= 'A' && c <= 'Z') value = c - 'A';
        else if (c >= 'a' && c <= 'z') value = c - 'a' + 26;
        else if (c >= '0' && c <= '9') value = c - '0' + 52;
        else if (c == '+') value = 62;
        else if (c == '/') value = 63;
        else if (c == '=' || c == '\n' || c == '\r' || c == ' ') continue;
        else kc::fatal("base64Decode: invalid character in the input");
        buffer = (buffer << 6) | static_cast<unsigned int>(value);
        bits += 6;
        if (bits >= 8) {
            bits -= 8;
            out += static_cast<char>((buffer >> bits) & 0xFF);
        }
    }
    return kc::String(out);
}

kc::String hexEncode(const kc::String& text) {
    static const char digits[] = "0123456789abcdef";
    std::string out;
    for (unsigned char c : text.data) {
        out += digits[c >> 4];
        out += digits[c & 15];
    }
    return kc::String(out);
}

kc::String hexDecode(const kc::String& text) {
    if (text.data.size() % 2 != 0) kc::fatal("hexDecode needs an even number of digits");
    auto value = [](char c) -> int {
        if (c >= '0' && c <= '9') return c - '0';
        if (c >= 'a' && c <= 'f') return c - 'a' + 10;
        if (c >= 'A' && c <= 'F') return c - 'A' + 10;
        kc::fatal("hexDecode: invalid hexadecimal digit");
    };
    std::string out;
    for (std::size_t i = 0; i < text.data.size(); i += 2) {
        out += static_cast<char>(value(text.data[i]) * 16 + value(text.data[i + 1]));
    }
    return kc::String(out);
}

kc::String urlEncode(const kc::String& text) {
    static const char digits[] = "0123456789ABCDEF";
    std::string out;
    for (unsigned char c : text.data) {
        if (std::isalnum(c) || c == '-' || c == '_' || c == '.' || c == '~') {
            out += static_cast<char>(c);
        } else {
            out += '%';
            out += digits[c >> 4];
            out += digits[c & 15];
        }
    }
    return kc::String(out);
}

kc::String urlDecode(const kc::String& text) {
    std::string out;
    for (std::size_t i = 0; i < text.data.size(); ++i) {
        char c = text.data[i];
        if (c == '%') {
            if (i + 2 >= text.data.size()) kc::fatal("urlDecode: incomplete escape sequence");
            std::string part = text.data.substr(i + 1, 2);
            try {
                std::size_t used = 0;
                int value = std::stoi(part, &used, 16);
                if (used != 2) throw std::invalid_argument("bad escape");
                out += static_cast<char>(value);
            } catch (...) {
                kc::fatal("urlDecode: invalid escape sequence");
            }
            i += 2;
        } else if (c == '+') {
            out += ' ';
        } else {
            out += c;
        }
    }
    return kc::String(out);
}

}  // namespace kc_sys_encoding
