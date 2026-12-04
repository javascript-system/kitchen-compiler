namespace kc_sys_math {

inline bool mul_overflows(long long a, long long b, long long& out) {
    if (a == 0 || b == 0) { out = 0; return false; }
    constexpr long long hi = std::numeric_limits<long long>::max();
    constexpr long long lo = std::numeric_limits<long long>::min();
    bool over = a > 0 ? (b > 0 ? a > hi / b : b < lo / a) : (b > 0 ? a < lo / b : b < hi / a);
    if (over) return true;
    out = a * b;
    return false;
}

template <class T>
T abs(T value) {
    return value < 0 ? -value : value;
}

template <class A, class B>
std::common_type_t<A, B> min(A a, B b) {
    using R = std::common_type_t<A, B>;
    return static_cast<R>(a) < static_cast<R>(b) ? static_cast<R>(a) : static_cast<R>(b);
}

template <class A, class B>
std::common_type_t<A, B> max(A a, B b) {
    using R = std::common_type_t<A, B>;
    return static_cast<R>(a) > static_cast<R>(b) ? static_cast<R>(a) : static_cast<R>(b);
}

template <class T, class L, class H>
std::common_type_t<T, L, H> clamp(T value, L low, H high) {
    using R = std::common_type_t<T, L, H>;
    R v = static_cast<R>(value);
    R lo = static_cast<R>(low);
    R hi = static_cast<R>(high);
    if (lo > hi) kc::fatal("clamp: the lower bound is greater than the upper bound");
    return v < lo ? lo : (v > hi ? hi : v);
}

template <class A, class B>
std::common_type_t<A, B> mod(A a, B b) {
    using R = std::common_type_t<A, B>;
    if (b == 0) kc::fatal("mod by zero");
    if constexpr (std::is_floating_point_v<R>) {
        R r = std::fmod(static_cast<R>(a), static_cast<R>(b));
        return (r != 0 && ((r < 0) != (static_cast<R>(b) < 0))) ? r + static_cast<R>(b) : r;
    } else {
        R x = static_cast<R>(a);
        R y = static_cast<R>(b);
        R r = x % y;
        return (r != 0 && ((r < 0) != (y < 0))) ? r + y : r;
    }
}

double sqrt(double value) {
    if (value < 0) kc::fatal("sqrt of a negative number");
    return std::sqrt(value);
}

double cbrt(double value) { return std::cbrt(value); }
double pow(double base, double exponent) { return std::pow(base, exponent); }
double hypot(double a, double b) { return std::hypot(a, b); }
double floor(double value) { return std::floor(value); }
double ceil(double value) { return std::ceil(value); }
double round(double value) { return std::round(value); }
double trunc(double value) { return std::trunc(value); }
double sin(double value) { return std::sin(value); }
double cos(double value) { return std::cos(value); }
double tan(double value) { return std::tan(value); }
double exp(double value) { return std::exp(value); }
double atan(double value) { return std::atan(value); }
double atan2(double y, double x) { return std::atan2(y, x); }
double sinh(double value) { return std::sinh(value); }
double cosh(double value) { return std::cosh(value); }
double tanh(double value) { return std::tanh(value); }

double asin(double value) {
    if (value < -1 || value > 1) kc::fatal("asin needs a value between -1 and 1");
    return std::asin(value);
}

double acos(double value) {
    if (value < -1 || value > 1) kc::fatal("acos needs a value between -1 and 1");
    return std::acos(value);
}

double log(double value) {
    if (value <= 0) kc::fatal("log of a non-positive number");
    return std::log(value);
}

double log2(double value) {
    if (value <= 0) kc::fatal("log2 of a non-positive number");
    return std::log2(value);
}

double log10(double value) {
    if (value <= 0) kc::fatal("log10 of a non-positive number");
    return std::log10(value);
}

double logBase(double value, double base) {
    if (value <= 0 || base <= 0 || base == 1) kc::fatal("logBase needs a positive value and a positive base other than 1");
    return std::log(value) / std::log(base);
}

double toRadians(double degrees) { return degrees * 3.141592653589793 / 180.0; }
double toDegrees(double radians) { return radians * 180.0 / 3.141592653589793; }

double lerp(double a, double b, double t) { return a + (b - a) * t; }

double remap(double value, double fromLow, double fromHigh, double toLow, double toHigh) {
    if (fromLow == fromHigh) kc::fatal("remap needs a source range with different bounds");
    return toLow + (value - fromLow) * (toHigh - toLow) / (fromHigh - fromLow);
}

long long sign(double value) {
    return value > 0 ? 1 : (value < 0 ? -1 : 0);
}

long long gcd(long long a, long long b) {
    a = a < 0 ? -a : a;
    b = b < 0 ? -b : b;
    while (b != 0) {
        long long t = a % b;
        a = b;
        b = t;
    }
    return a;
}

long long lcm(long long a, long long b) {
    if (a == 0 || b == 0) return 0;
    long long g = gcd(a, b);
    long long result = 0;
    if (mul_overflows(a / g, b < 0 ? -b : b, result)) kc::fatal("integer overflow in lcm");
    return result < 0 ? -result : result;
}

long long factorial(long long n) {
    if (n < 0) kc::fatal("factorial of a negative number");
    if (n > 20) kc::fatal("factorial overflows an Int for n > 20");
    long long result = 1;
    for (long long i = 2; i <= n; ++i) result *= i;
    return result;
}

long long fibonacci(long long n) {
    if (n < 0) kc::fatal("fibonacci of a negative number");
    if (n > 92) kc::fatal("fibonacci overflows an Int for n > 92");
    long long a = 0, b = 1;
    for (long long i = 0; i < n; ++i) {
        long long next = a + b;
        a = b;
        b = next;
    }
    return a;
}

bool isPrime(long long n) {
    if (n < 2) return false;
    if (n < 4) return true;
    if (n % 2 == 0) return false;
    for (long long i = 3; i * i <= n; i += 2) {
        if (n % i == 0) return false;
    }
    return true;
}

bool isNaN(double value) { return std::isnan(value); }
bool isInfinite(double value) { return std::isinf(value); }

}  // namespace kc_sys_math
