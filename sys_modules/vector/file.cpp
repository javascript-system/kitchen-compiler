namespace kc_sys_vector {

template <class V>
using elem_t = typename V::value_type;

template <class V, class T>
void push(V& items, const T& item) {
    items.push_back(item);
}

template <class V>
auto pop(V& items) {
    if (items.empty()) kc::fatal("pop on an empty vector");
    auto item = items.back();
    items.pop_back();
    return item;
}

template <class V>
long long length(const V& items) {
    return static_cast<long long>(items.size());
}

template <class V>
bool isEmpty(const V& items) {
    return items.empty();
}

template <class V>
void clear(V& items) {
    items.clear();
}

template <class V, class T>
void insert(V& items, long long index, const T& item) {
    if (index < 0 || index > static_cast<long long>(items.size())) kc::fatal("insert index is out of range");
    items.insert(items.begin() + index, item);
}

template <class V>
void remove(V& items, long long index) {
    if (index < 0 || index >= static_cast<long long>(items.size())) kc::fatal("remove index is out of range");
    items.erase(items.begin() + index);
}

template <class V, class T>
bool removeValue(V& items, const T& item) {
    for (std::size_t i = 0; i < items.size(); ++i) {
        if (items[i] == item) {
            items.erase(items.begin() + static_cast<long long>(i));
            return true;
        }
    }
    return false;
}

template <class V>
void unique(V& items) {
    V result;
    for (const auto& item : items) {
        bool seen = false;
        for (const auto& kept : result) {
            if (kept == item) { seen = true; break; }
        }
        if (!seen) result.push_back(item);
    }
    items = result;
}

template <class V, class W>
void extend(V& items, const W& other) {
    std::vector<elem_t<V>> copy(other.begin(), other.end());
    for (const auto& item : copy) items.push_back(item);
}

template <class V>
void truncate(V& items, long long size) {
    if (size < 0) kc::fatal("truncate needs a non-negative size");
    if (static_cast<std::size_t>(size) < items.size()) items.erase(items.begin() + size, items.end());
}

template <class V>
auto first(const V& items) {
    if (items.empty()) kc::fatal("first of an empty vector");
    return items.front();
}

template <class V>
auto last(const V& items) {
    if (items.empty()) kc::fatal("last of an empty vector");
    return items.back();
}

template <class V>
auto max(const V& items) {
    if (items.empty()) kc::fatal("max of an empty vector");
    return *std::max_element(items.begin(), items.end());
}

template <class V>
auto min(const V& items) {
    if (items.empty()) kc::fatal("min of an empty vector");
    return *std::min_element(items.begin(), items.end());
}

template <class V>
auto sum(const V& items) {
    elem_t<V> total{};
    for (const auto& item : items) total = total + item;
    return total;
}

template <class V, class T>
bool contains(const V& items, const T& item) {
    for (const auto& element : items) {
        if (element == item) return true;
    }
    return false;
}

template <class V, class T>
long long indexOf(const V& items, const T& item) {
    for (std::size_t i = 0; i < items.size(); ++i) {
        if (items[i] == item) return static_cast<long long>(i);
    }
    return -1;
}

template <class V, class T>
long long count(const V& items, const T& item) {
    long long total = 0;
    for (const auto& element : items) {
        if (element == item) ++total;
    }
    return total;
}

template <class V>
void reverse(V& items) {
    std::reverse(items.begin(), items.end());
}

template <class V>
void sort(V& items) {
    std::sort(items.begin(), items.end());
}

template <class V>
void sortDesc(V& items) {
    std::sort(items.begin(), items.end(), [](const auto& a, const auto& b) { return b < a; });
}

template <class V, class F>
void sortBy(V& items, F key) {
    std::stable_sort(items.begin(), items.end(), [&](const auto& a, const auto& b) { return key(a) < key(b); });
}

template <class V>
bool isSorted(const V& items) {
    return std::is_sorted(items.begin(), items.end());
}

template <class V, class T>
long long binarySearch(const V& items, const T& item) {
    auto found = std::lower_bound(items.begin(), items.end(), item);
    if (found != items.end() && !(item < *found)) return static_cast<long long>(found - items.begin());
    return -1;
}

template <class V>
void swap(V& items, long long a, long long b) {
    long long size = static_cast<long long>(items.size());
    if (a < 0 || a >= size || b < 0 || b >= size) kc::fatal("swap index is out of range");
    std::swap(items[static_cast<std::size_t>(a)], items[static_cast<std::size_t>(b)]);
}

template <class V>
std::vector<elem_t<V>> slice(const V& items, long long from, long long to) {
    long long size = static_cast<long long>(items.size());
    if (from < 0) from = 0;
    if (to > size) to = size;
    std::vector<elem_t<V>> result;
    for (long long i = from; i < to; ++i) result.push_back(items[static_cast<std::size_t>(i)]);
    return result;
}

template <class V>
std::vector<elem_t<V>> head(const V& items, long long amount) {
    if (amount < 0) kc::fatal("head needs a non-negative amount");
    return slice(items, 0, amount);
}

template <class V>
std::vector<elem_t<V>> tail(const V& items, long long amount) {
    if (amount < 0) kc::fatal("tail needs a non-negative amount");
    long long size = static_cast<long long>(items.size());
    return slice(items, size - amount, size);
}

template <class V>
std::vector<elem_t<V>> copy(const V& items) {
    return std::vector<elem_t<V>>(items.begin(), items.end());
}

template <class V, class W>
std::vector<elem_t<V>> concat(const V& a, const W& b) {
    std::vector<elem_t<V>> result(a.begin(), a.end());
    for (const auto& item : b) result.push_back(item);
    return result;
}

template <class V>
kc::String join(const V& items, const kc::String& separator) {
    std::string result;
    bool first_item = true;
    for (const auto& item : items) {
        if (!first_item) result += separator.data;
        first_item = false;
        result += kc::to_str(item).data;
    }
    return kc::String(result);
}

template <class V, class F>
void each(const V& items, F action) {
    for (auto item : items) action(item);
}

template <class V, class F>
std::vector<elem_t<V>> filter(const V& items, F predicate) {
    std::vector<elem_t<V>> result;
    for (auto item : items) {
        if (predicate(item)) result.push_back(item);
    }
    return result;
}

template <class V, class F>
bool any(const V& items, F predicate) {
    for (auto item : items) {
        if (predicate(item)) return true;
    }
    return false;
}

template <class V, class F>
bool all(const V& items, F predicate) {
    for (auto item : items) {
        if (!predicate(item)) return false;
    }
    return true;
}

template <class V, class F>
long long countIf(const V& items, F predicate) {
    long long total = 0;
    for (auto item : items) {
        if (predicate(item)) ++total;
    }
    return total;
}

template <class V, class F>
long long findIndex(const V& items, F predicate) {
    for (std::size_t i = 0; i < items.size(); ++i) {
        auto item = items[i];
        if (predicate(item)) return static_cast<long long>(i);
    }
    return -1;
}

template <class V, class T, class F>
T reduce(const V& items, T initial, F combine) {
    T total = initial;
    for (auto item : items) total = combine(total, item);
    return total;
}

template <class T>
std::vector<std::decay_t<T>> fill(const T& value, long long amount) {
    if (amount < 0) kc::fatal("fill needs a non-negative amount");
    return std::vector<std::decay_t<T>>(static_cast<std::size_t>(amount), value);
}

std::vector<long long> range(long long count) {
    std::vector<long long> result;
    for (long long i = 0; i < count; ++i) {
        result.push_back(i);
    }
    return result;
}

std::vector<long long> rangeBetween(long long from, long long to, long long step) {
    if (step == 0) kc::fatal("range step cannot be zero");
    std::vector<long long> result;
    if (step > 0) {
        for (long long i = from; i < to; i += step) result.push_back(i);
    } else {
        for (long long i = from; i > to; i += step) result.push_back(i);
    }
    return result;
}

}  // namespace kc_sys_vector
