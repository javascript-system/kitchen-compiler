namespace kc_sys_stats {

template <class V>
std::vector<double> numbers(const V& items) {
    std::vector<double> result;
    result.reserve(items.size());
    for (const auto& item : items) result.push_back(static_cast<double>(item));
    return result;
}

template <class V>
double mean(const V& items) {
    if (items.empty()) kc::fatal("mean of an empty collection");
    double total = 0;
    for (const auto& item : items) total += static_cast<double>(item);
    return total / static_cast<double>(items.size());
}

template <class V>
double median(const V& items) {
    if (items.empty()) kc::fatal("median of an empty collection");
    auto values = numbers(items);
    std::sort(values.begin(), values.end());
    std::size_t middle = values.size() / 2;
    if (values.size() % 2 == 1) return values[middle];
    return (values[middle - 1] + values[middle]) / 2.0;
}

template <class V>
double variance(const V& items) {
    if (items.empty()) kc::fatal("variance of an empty collection");
    double average = mean(items);
    double total = 0;
    for (const auto& item : items) {
        double diff = static_cast<double>(item) - average;
        total += diff * diff;
    }
    return total / static_cast<double>(items.size());
}

template <class V>
double stddev(const V& items) {
    return std::sqrt(variance(items));
}

template <class V>
auto mode(const V& items) {
    if (items.empty()) kc::fatal("mode of an empty collection");
    using T = typename V::value_type;
    T best = items[0];
    long long best_count = 0;
    for (const auto& candidate : items) {
        long long total = 0;
        for (const auto& item : items) {
            if (item == candidate) ++total;
        }
        if (total > best_count) {
            best_count = total;
            best = candidate;
        }
    }
    return best;
}

template <class V>
double product(const V& items) {
    double total = 1;
    for (const auto& item : items) total *= static_cast<double>(item);
    return total;
}

template <class V>
double percentile(const V& items, double percent) {
    if (items.empty()) kc::fatal("percentile of an empty collection");
    if (percent < 0 || percent > 100) kc::fatal("percentile needs a value between 0 and 100");
    auto values = numbers(items);
    std::sort(values.begin(), values.end());
    double position = percent / 100.0 * static_cast<double>(values.size() - 1);
    std::size_t low = static_cast<std::size_t>(std::floor(position));
    std::size_t high = static_cast<std::size_t>(std::ceil(position));
    double fraction = position - static_cast<double>(low);
    return values[low] + (values[high] - values[low]) * fraction;
}

template <class V>
double range(const V& items) {
    if (items.empty()) kc::fatal("range of an empty collection");
    auto values = numbers(items);
    auto bounds = std::minmax_element(values.begin(), values.end());
    return *bounds.second - *bounds.first;
}

}  // namespace kc_sys_stats
