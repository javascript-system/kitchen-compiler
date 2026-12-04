namespace kc_sys_int {

inline bool mul_overflows(long long a, long long b, long long& out) {
    if (a == 0 || b == 0) { out = 0; return false; }
    constexpr long long hi = std::numeric_limits<long long>::max();
    constexpr long long lo = std::numeric_limits<long long>::min();
    bool over = a > 0 ? (b > 0 ? a > hi / b : b < lo / a) : (b > 0 ? a < lo / b : b < hi / a);
    if (over) return true;
    out = a * b;
    return false;
}

kc::String toString(long long value) { return kc::String(std::to_string(value)); }

kc::String toBase(long long value, long long base) {
    if (base < 2 || base > 36) kc::fatal("toBase needs a base between 2 and 36");
    if (value == 0) return kc::String("0");
    bool negative = value < 0;
    unsigned long long magnitude = negative ? 0ULL - static_cast<unsigned long long>(value)
                                            : static_cast<unsigned long long>(value);
    std::string digits;
    while (magnitude > 0) {
        unsigned long long digit = magnitude % static_cast<unsigned long long>(base);
        digits += static_cast<char>(digit < 10 ? '0' + digit : 'a' + (digit - 10));
        magnitude /= static_cast<unsigned long long>(base);
    }
    if (negative) digits += '-';
    std::reverse(digits.begin(), digits.end());
    return kc::String(digits);
}

kc::String toHex(long long value) { return toBase(value, 16); }
kc::String toBin(long long value) { return toBase(value, 2); }

long long parseBase(const kc::String& text, long long base) {
    if (base < 2 || base > 36) kc::fatal("parseBase needs a base between 2 and 36");
    try {
        std::size_t used = 0;
        long long value = std::stoll(text.data, &used, static_cast<int>(base));
        if (used != text.data.size()) throw std::invalid_argument("trailing characters");
        return value;
    } catch (...) {
        kc::fatal("cannot parse '" + text.data + "' as a base-" + std::to_string(base) + " integer");
    }
}

bool isEven(long long value) { return value % 2 == 0; }
bool isOdd(long long value) { return value % 2 != 0; }

long long ipow(long long base, long long exponent) {
    if (exponent < 0) kc::fatal("ipow needs a non-negative exponent");
    long long result = 1;
    while (exponent > 0) {
        if (exponent & 1) {
            if (mul_overflows(result, base, result)) kc::fatal("integer overflow in ipow");
        }
        exponent >>= 1;
        if (exponent > 0 && mul_overflows(base, base, base)) kc::fatal("integer overflow in ipow");
    }
    return result;
}

long long isqrt(long long value) {
    if (value < 0) kc::fatal("isqrt of a negative number");
    long long root = static_cast<long long>(std::sqrt(static_cast<double>(value)));
    while (root * root > value) --root;
    while ((root + 1) * (root + 1) <= value) ++root;
    return root;
}

std::vector<long long> digits(long long value) {
    std::vector<long long> result;
    unsigned long long magnitude = value < 0 ? 0ULL - static_cast<unsigned long long>(value)
                                             : static_cast<unsigned long long>(value);
    if (magnitude == 0) result.push_back(0);
    while (magnitude > 0) {
        result.push_back(static_cast<long long>(magnitude % 10));
        magnitude /= 10;
    }
    std::reverse(result.begin(), result.end());
    return result;
}

long long digitSum(long long value) {
    long long total = 0;
    for (long long digit : digits(value)) total += digit;
    return total;
}

long long digitCount(long long value) {
    return static_cast<long long>(digits(value).size());
}

long long popcount(long long value) {
    unsigned long long bits = static_cast<unsigned long long>(value);
    long long total = 0;
    while (bits) {
        total += static_cast<long long>(bits & 1ULL);
        bits >>= 1;
    }
    return total;
}

long long bitLength(long long value) {
    unsigned long long bits = value < 0 ? ~static_cast<unsigned long long>(value) : static_cast<unsigned long long>(value);
    long long total = 0;
    while (bits) {
        ++total;
        bits >>= 1;
    }
    return total;
}

long long compare(long long a, long long b) { return a < b ? -1 : (a > b ? 1 : 0); }

}  // namespace kc_sys_int
