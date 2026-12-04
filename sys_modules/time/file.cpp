namespace kc_sys_time {

inline long long floor_div(long long a, long long b) {
    long long q = a / b;
    return (a % b != 0 && ((a < 0) != (b < 0))) ? q - 1 : q;
}

inline std::tm local_parts(long long stamp) {
    std::time_t seconds = static_cast<std::time_t>(floor_div(stamp, 1000));
    std::tm parts{};
#if defined(_WIN32)
    localtime_s(&parts, &seconds);
#else
    localtime_r(&seconds, &parts);
#endif
    return parts;
}

inline std::tm utc_parts(long long stamp) {
    std::time_t seconds = static_cast<std::time_t>(floor_div(stamp, 1000));
    std::tm parts{};
#if defined(_WIN32)
    gmtime_s(&parts, &seconds);
#else
    gmtime_r(&seconds, &parts);
#endif
    return parts;
}

long long now() {
    auto since_epoch = std::chrono::system_clock::now().time_since_epoch();
    return std::chrono::duration_cast<std::chrono::milliseconds>(since_epoch).count();
}

long long monotonic() {
    auto since_start = std::chrono::steady_clock::now().time_since_epoch();
    return std::chrono::duration_cast<std::chrono::milliseconds>(since_start).count();
}

long long elapsed(long long since) {
    return monotonic() - since;
}

void sleep(long long milliseconds) {
    kc::sleep_ms(milliseconds);
}

long long year(long long stamp) { return local_parts(stamp).tm_year + 1900LL; }
long long month(long long stamp) { return local_parts(stamp).tm_mon + 1LL; }
long long day(long long stamp) { return local_parts(stamp).tm_mday; }
long long hour(long long stamp) { return local_parts(stamp).tm_hour; }
long long minute(long long stamp) { return local_parts(stamp).tm_min; }
long long second(long long stamp) { return local_parts(stamp).tm_sec; }
long long weekday(long long stamp) { return local_parts(stamp).tm_wday; }
long long dayOfYear(long long stamp) { return local_parts(stamp).tm_yday + 1LL; }

bool isLeapYear(long long y) {
    return (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
}

long long daysInMonth(long long y, long long m) {
    if (m < 1 || m > 12) kc::fatal("daysInMonth needs a month between 1 and 12");
    static const long long days[] = {31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31};
    return (m == 2 && isLeapYear(y)) ? 29 : days[m - 1];
}

long long make(long long y, long long m, long long d, long long h, long long mi, long long s) {
    if (m < 1 || m > 12) kc::fatal("make needs a month between 1 and 12");
    if (d < 1 || d > daysInMonth(y, m)) kc::fatal("make needs a valid day of the month");
    if (h < 0 || h > 23 || mi < 0 || mi > 59 || s < 0 || s > 60) kc::fatal("make needs a valid time of day");
    std::tm parts{};
    parts.tm_year = static_cast<int>(y - 1900);
    parts.tm_mon = static_cast<int>(m - 1);
    parts.tm_mday = static_cast<int>(d);
    parts.tm_hour = static_cast<int>(h);
    parts.tm_min = static_cast<int>(mi);
    parts.tm_sec = static_cast<int>(s);
    parts.tm_isdst = -1;
    std::time_t seconds = std::mktime(&parts);
    if (seconds == static_cast<std::time_t>(-1)) kc::fatal("make: the date cannot be represented");
    return static_cast<long long>(seconds) * 1000LL;
}

kc::String format(long long stamp, const kc::String& pattern) {
    std::tm parts = local_parts(stamp);
    char buffer[512];
    std::size_t written = std::strftime(buffer, sizeof(buffer), pattern.data.c_str(), &parts);
    if (written == 0 && !pattern.data.empty()) kc::fatal("format: the pattern is invalid or the result is too long");
    return kc::String(std::string(buffer, written));
}

kc::String formatUtc(long long stamp, const kc::String& pattern) {
    std::tm parts = utc_parts(stamp);
    char buffer[512];
    std::size_t written = std::strftime(buffer, sizeof(buffer), pattern.data.c_str(), &parts);
    if (written == 0 && !pattern.data.empty()) kc::fatal("formatUtc: the pattern is invalid or the result is too long");
    return kc::String(std::string(buffer, written));
}

kc::String iso(long long stamp) {
    long long millis = stamp - floor_div(stamp, 1000) * 1000;
    std::tm parts = utc_parts(stamp);
    char buffer[64];
    std::size_t written = std::strftime(buffer, sizeof(buffer), "%Y-%m-%dT%H:%M:%S", &parts);
    char tail[16];
    std::snprintf(tail, sizeof(tail), ".%03lldZ", millis);
    return kc::String(std::string(buffer, written) + tail);
}

kc::String duration(long long milliseconds) {
    bool negative = milliseconds < 0;
    unsigned long long total = negative ? 0ULL - static_cast<unsigned long long>(milliseconds)
                                        : static_cast<unsigned long long>(milliseconds);
    unsigned long long days = total / 86400000ULL;
    unsigned long long hours = total / 3600000ULL % 24;
    unsigned long long minutes = total / 60000ULL % 60;
    unsigned long long seconds = total / 1000ULL % 60;
    unsigned long long millis = total % 1000;
    std::string text;
    if (days) text += std::to_string(days) + "d ";
    if (days || hours) text += std::to_string(hours) + "h ";
    if (days || hours || minutes) text += std::to_string(minutes) + "m ";
    text += std::to_string(seconds) + "s";
    if (!days && !hours && !minutes) text += " " + std::to_string(millis) + "ms";
    return kc::String((negative ? "-" : "") + text);
}

}  // namespace kc_sys_time
