namespace kc_sys_test {

template <class T>
std::string show(const T& value) {
    if constexpr (std::is_same_v<T, kc::String>) {
        return "\"" + value.data + "\"";
    } else if constexpr (std::is_same_v<T, char>) {
        return std::string("'") + value + "'";
    } else if constexpr (std::is_same_v<T, bool> || std::is_arithmetic_v<T>) {
        return kc::to_str(value).data;
    } else if constexpr (std::is_same_v<T, std::string>) {
        return "\"" + value + "\"";
    } else {
        std::string text = "[";
        bool first_item = true;
        for (const auto& item : value) {
            if (!first_item) text += ", ";
            first_item = false;
            text += show(item);
        }
        return text + "]";
    }
}

template <class A, class B>
bool same_value(const A& a, const B& b) {
    if constexpr (std::is_arithmetic_v<A> && std::is_arithmetic_v<B>) {
        return a == b;
    } else if constexpr (std::is_same_v<A, B>) {
        return a == b;
    } else if constexpr (std::is_same_v<A, kc::String> || std::is_same_v<B, kc::String> ||
                         std::is_arithmetic_v<A> || std::is_arithmetic_v<B>) {
        return false;
    } else {
        if (a.size() != b.size()) return false;
        auto left = a.begin();
        auto right = b.begin();
        for (; left != a.end(); ++left, ++right) {
            if (!same_value(*left, *right)) return false;
        }
        return true;
    }
}

[[noreturn]] void raise(const std::string& message, const kc::String& note) {
    kc::fatal("test failed: " + message + (note.data.empty() ? std::string() : " (" + note.data + ")"));
}

void check(bool condition, const kc::String& note) {
    if (!condition) raise("the condition is false", note);
}

void fail(const kc::String& note) {
    raise("explicit failure", note);
}

template <class A, class B>
void equal(const A& a, const B& b, const kc::String& note) {
    if (!same_value(a, b)) raise("expected " + show(a) + " to equal " + show(b), note);
}

template <class A, class B>
void notEqual(const A& a, const B& b, const kc::String& note) {
    if (same_value(a, b)) raise("expected " + show(a) + " to differ from " + show(b), note);
}

void approx(double a, double b, double tolerance, const kc::String& note) {
    if (std::fabs(a - b) > tolerance) {
        raise("expected " + kc::to_str(a).data + " to be within " + kc::to_str(tolerance).data + " of " + kc::to_str(b).data, note);
    }
}

void notice(const kc::String& message) {
    std::cout << "[ok] " << message.data << std::endl;
}

}  // namespace kc_sys_test
