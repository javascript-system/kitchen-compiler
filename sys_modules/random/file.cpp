namespace kc_sys_random {

inline std::mt19937_64& engine() {
    static std::mt19937_64 generator{std::random_device{}()};
    return generator;
}

void seed(long long value) {
    engine().seed(static_cast<unsigned long long>(value));
}

long long between(long long low, long long high) {
    if (low > high) kc::fatal("random::between needs low <= high");
    std::uniform_int_distribution<long long> distribution(low, high);
    return distribution(engine());
}

double unit() {
    std::uniform_real_distribution<double> distribution(0.0, 1.0);
    return distribution(engine());
}

double decimal(double low, double high) {
    if (low > high) kc::fatal("random::decimal needs low <= high");
    return low + (high - low) * unit();
}

double gaussian(double mean, double deviation) {
    if (deviation < 0) kc::fatal("random::gaussian needs a non-negative deviation");
    std::normal_distribution<double> distribution(mean, deviation);
    return distribution(engine());
}

bool chance(double probability) {
    return unit() < probability;
}

bool coin() {
    return between(0, 1) == 1;
}

template <class V>
auto pick(const V& items) {
    if (items.empty()) kc::fatal("random::pick from an empty collection");
    return items[static_cast<std::size_t>(between(0, static_cast<long long>(items.size()) - 1))];
}

template <class V, class W>
auto pickWeighted(const V& items, const W& weights) {
    if (items.empty()) kc::fatal("random::pickWeighted from an empty collection");
    if (items.size() != weights.size()) kc::fatal("random::pickWeighted needs one weight per item");
    double total = 0;
    for (const auto& weight : weights) {
        if (static_cast<double>(weight) < 0) kc::fatal("random::pickWeighted needs non-negative weights");
        total += static_cast<double>(weight);
    }
    if (total <= 0) kc::fatal("random::pickWeighted needs at least one positive weight");
    double target = unit() * total;
    double running = 0;
    for (std::size_t i = 0; i < items.size(); ++i) {
        running += static_cast<double>(weights[i]);
        if (target < running) return items[i];
    }
    return items[items.size() - 1];
}

template <class V>
void shuffle(V& items) {
    std::shuffle(items.begin(), items.end(), engine());
}

template <class V>
std::vector<typename V::value_type> sample(const V& items, long long amount) {
    if (amount < 0 || amount > static_cast<long long>(items.size())) kc::fatal("random::sample amount is out of range");
    std::vector<typename V::value_type> copy(items.begin(), items.end());
    std::shuffle(copy.begin(), copy.end(), engine());
    copy.resize(static_cast<std::size_t>(amount));
    return copy;
}

kc::String text(long long length) {
    if (length < 0) kc::fatal("random::text needs a non-negative length");
    static const char alphabet[] = "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789";
    std::string result;
    for (long long i = 0; i < length; ++i) result += alphabet[between(0, 61)];
    return kc::String(result);
}

kc::String hex(long long length) {
    if (length < 0) kc::fatal("random::hex needs a non-negative length");
    static const char alphabet[] = "0123456789abcdef";
    std::string result;
    for (long long i = 0; i < length; ++i) result += alphabet[between(0, 15)];
    return kc::String(result);
}

kc::String uuid() {
    std::string value = hex(32).data;
    value[12] = '4';
    value[16] = "89ab"[between(0, 3)];
    return kc::String(value.substr(0, 8) + "-" + value.substr(8, 4) + "-" + value.substr(12, 4) + "-" +
                      value.substr(16, 4) + "-" + value.substr(20, 12));
}

}  // namespace kc_sys_random
