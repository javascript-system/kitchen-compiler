namespace kc_sys_array {

template <class A>
using elem_t = typename A::value_type;

template <class A>
long long length(const A& items) {
    return static_cast<long long>(items.size());
}

template <class A>
bool isEmpty(const A& items) {
    return items.empty();
}

template <class A>
auto first(const A& items) {
    if (items.empty()) kc::fatal("first of an empty array");
    return items.front();
}

template <class A>
auto last(const A& items) {
    if (items.empty()) kc::fatal("last of an empty array");
    return items.back();
}

template <class A>
auto sum(const A& items) {
    elem_t<A> total{};
    for (const auto& item : items) total = total + item;
    return total;
}

template <class A>
auto min(const A& items) {
    if (items.empty()) kc::fatal("min of an empty array");
    return *std::min_element(items.begin(), items.end());
}

template <class A>
auto max(const A& items) {
    if (items.empty()) kc::fatal("max of an empty array");
    return *std::max_element(items.begin(), items.end());
}

template <class A, class T>
bool contains(const A& items, const T& item) {
    for (const auto& element : items) {
        if (element == item) return true;
    }
    return false;
}

template <class A, class T>
long long indexOf(const A& items, const T& item) {
    for (std::size_t i = 0; i < items.size(); ++i) {
        if (items[i] == item) return static_cast<long long>(i);
    }
    return -1;
}

template <class A, class T>
long long count(const A& items, const T& item) {
    long long total = 0;
    for (const auto& element : items) {
        if (element == item) ++total;
    }
    return total;
}

template <class A>
void reverse(A& items) {
    std::reverse(items.begin(), items.end());
}

template <class A>
void sort(A& items) {
    std::sort(items.begin(), items.end());
}

template <class A>
void sortDesc(A& items) {
    std::sort(items.begin(), items.end(), [](const auto& a, const auto& b) { return b < a; });
}

template <class A>
bool isSorted(const A& items) {
    return std::is_sorted(items.begin(), items.end());
}

template <class A, class T>
long long binarySearch(const A& items, const T& item) {
    auto found = std::lower_bound(items.begin(), items.end(), item);
    if (found != items.end() && !(item < *found)) return static_cast<long long>(found - items.begin());
    return -1;
}

template <class A>
void swap(A& items, long long a, long long b) {
    long long size = static_cast<long long>(items.size());
    if (a < 0 || a >= size || b < 0 || b >= size) kc::fatal("swap index is out of range");
    std::swap(items[static_cast<std::size_t>(a)], items[static_cast<std::size_t>(b)]);
}

template <class A, class T>
void fill(A& items, const T& value) {
    for (auto& item : items) item = value;
}

template <class A>
void rotate(A& items, long long amount) {
    if (items.empty()) return;
    long long size = static_cast<long long>(items.size());
    long long shift = ((amount % size) + size) % size;
    std::rotate(items.begin(), items.begin() + shift, items.end());
}

template <class A>
std::vector<elem_t<A>> toVector(const A& items) {
    return std::vector<elem_t<A>>(items.begin(), items.end());
}

template <class A>
std::vector<elem_t<A>> reversed(const A& items) {
    return std::vector<elem_t<A>>(items.rbegin(), items.rend());
}

template <class A>
std::vector<elem_t<A>> sorted(const A& items) {
    std::vector<elem_t<A>> result(items.begin(), items.end());
    std::sort(result.begin(), result.end());
    return result;
}

template <class A>
std::vector<elem_t<A>> slice(const A& items, long long from, long long to) {
    long long size = static_cast<long long>(items.size());
    if (from < 0) from = 0;
    if (to > size) to = size;
    std::vector<elem_t<A>> result;
    for (long long i = from; i < to; ++i) result.push_back(items[static_cast<std::size_t>(i)]);
    return result;
}

template <class A, class B>
bool equals(const A& a, const B& b) {
    if (a.size() != b.size()) return false;
    for (std::size_t i = 0; i < a.size(); ++i) {
        if (!(a[i] == b[i])) return false;
    }
    return true;
}

template <class A>
kc::String join(const A& items, const kc::String& separator) {
    std::string result;
    bool first_item = true;
    for (const auto& item : items) {
        if (!first_item) result += separator.data;
        first_item = false;
        result += kc::to_str(item).data;
    }
    return kc::String(result);
}

}  // namespace kc_sys_array
