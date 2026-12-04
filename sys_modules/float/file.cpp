namespace kc_sys_float {

kc::String toString(double value) { return kc::to_str(value); }

kc::String toFixed(double value, long long decimals) {
    if (decimals < 0 || decimals > 30) kc::fatal("toFixed needs between 0 and 30 decimals");
    std::ostringstream stream;
    stream << std::fixed << std::setprecision(static_cast<int>(decimals)) << value;
    return kc::String(stream.str());
}

double roundTo(double value, long long decimals) {
    if (decimals < 0 || decimals > 15) kc::fatal("roundTo needs between 0 and 15 decimals");
    double factor = std::pow(10.0, static_cast<double>(decimals));
    return std::round(value * factor) / factor;
}

double truncate(double value) { return std::trunc(value); }
double fraction(double value) { return value - std::trunc(value); }

bool isNaN(double value) { return std::isnan(value); }
bool isInfinite(double value) { return std::isinf(value); }
bool isFinite(double value) { return std::isfinite(value); }

bool approxEqual(double a, double b, double tolerance) {
    return std::fabs(a - b) <= tolerance;
}

long long toInt(double value) {
    if (std::isnan(value)) kc::fatal("toInt of NaN");
    if (value >= 9.2233720368547758e18 || value < -9.2233720368547758e18) kc::fatal("toInt: the value does not fit in an Int");
    return static_cast<long long>(value);
}

long long compare(double a, double b) { return a < b ? -1 : (a > b ? 1 : 0); }

}  // namespace kc_sys_float
