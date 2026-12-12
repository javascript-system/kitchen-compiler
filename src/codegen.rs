use crate::ast::*;
use crate::modules::{Loaded, Unit, UnitKind};
use crate::sema::{SemaResult, Ty};
use std::collections::{HashMap, HashSet};
use std::time::{SystemTime, UNIX_EPOCH};

const RUNTIME_INCLUDES: &[&str] = &[
    "algorithm",
    "array",
    "cmath",
    "chrono",
    "cstdint",
    "cstdlib",
    "functional",
    "iomanip",
    "iostream",
    "limits",
    "sstream",
    "string",
    "thread",
    "type_traits",
    "variant",
    "vector",
];

const RUNTIME: &str = r####"namespace kc {

struct String {
    std::string data;
    String() = default;
    String(const char* text) : data(text) {}
    String(const std::string& text) : data(text) {}
    String(std::string&& text) : data(std::move(text)) {}
    std::size_t size() const { return data.size(); }
    char& operator[](std::size_t index) { return data[index]; }
    const char& operator[](std::size_t index) const { return data[index]; }
    std::string::iterator begin() { return data.begin(); }
    std::string::iterator end() { return data.end(); }
    std::string::const_iterator begin() const { return data.begin(); }
    std::string::const_iterator end() const { return data.end(); }
};

inline bool operator==(const String& a, const String& b) { return a.data == b.data; }
inline bool operator!=(const String& a, const String& b) { return a.data != b.data; }
inline bool operator<(const String& a, const String& b) { return a.data < b.data; }
inline bool operator>(const String& a, const String& b) { return a.data > b.data; }
inline bool operator<=(const String& a, const String& b) { return a.data <= b.data; }
inline bool operator>=(const String& a, const String& b) { return a.data >= b.data; }
inline String operator+(const String& a, const String& b) { return String(a.data + b.data); }

inline std::function<void(String&)> exit_hook;

[[noreturn]] inline void finish(int code, String reason) {
    static bool running = false;
    if (!running && exit_hook) {
        running = true;
        exit_hook(reason);
    }
    std::cout.flush();
    std::exit(code);
}

[[noreturn]] inline void terminate(int code) {
    finish(code, String("exited/" + std::to_string(code)));
}

[[noreturn]] inline void terminate_error(const String& message) {
    std::cerr << message.data << std::endl;
    finish(1, message);
}

[[noreturn]] inline void fatal(const std::string& message) {
    terminate_error(String("runtime error: " + message));
}

inline long long call_depth = 0;

// Created at the start of every function, recipe and lambda. It counts nested
// calls, so runaway recursion stops with a clear error instead of a crash (or
// an endless loop when the C++ compiler turns the recursion into a jump).
// Identifies a function, recipe or lambda by where it is declared. `watch ... usage`
// hands one of these to its body, and `*=` compares them.
struct FnRef {
    const char* name;
    long long file;
    long long line;
    long long col;
};

inline bool operator==(const FnRef& a, const FnRef& b) {
    return a.file == b.file && a.line == b.line && a.col == b.col;
}

#ifdef KC_TRACK_USAGE
// Only exists when the program contains a `watch ... usage`: the functions that are
// running right now, innermost last.
inline std::vector<FnRef> fn_stack;
#endif

inline FnRef current_fn() {
#ifdef KC_TRACK_USAGE
    if (!fn_stack.empty()) return fn_stack.back();
#endif
    return FnRef{"<global>", -1, 0, 0};
}

struct CallGuard {
    bool pushed = false;
    CallGuard() { enter(); }
    explicit CallGuard(const FnRef& fn) {
        enter();
#ifdef KC_TRACK_USAGE
        fn_stack.push_back(fn);
        pushed = true;
#else
        (void)fn;
#endif
    }
    void enter() {
        if (++call_depth > KC_MAX_CALL_DEPTH) {
            call_depth = 0;  // lets the exit function run normally
            fatal("maximum call depth exceeded (limit: " + std::to_string(KC_MAX_CALL_DEPTH) +
                  "). This is usually infinite recursion; to raise the limit, set "
                  "'__MAX_CALL_DEPTH = <number>;' at the top of the main file");
        }
    }
    ~CallGuard() {
        --call_depth;
#ifdef KC_TRACK_USAGE
        if (pushed) fn_stack.pop_back();
#endif
    }
    CallGuard(const CallGuard&) = delete;
    CallGuard& operator=(const CallGuard&) = delete;
};

inline String to_str(const FnRef& fn) { return String(fn.name); }
inline bool same(const FnRef& a, const FnRef& b) { return a == b; }

// ---- watch -------------------------------------------------------------------
// `watch x { ... }` registers a Watch for the address of `x` that lives until the
// end of the enclosing block. Code that assigns to a watched name calls changed();
// code that reads one calls used() (only in programs with a `watch ... usage`).
struct WatchEntry {
    const void* addr;
    bool on_use;
    bool running;
    std::function<void(const FnRef&)> fn;
};

inline std::vector<WatchEntry*> watch_list;

struct Watch {
    WatchEntry entry;
    template <class F>
    Watch(const void* addr, bool on_use, F fn) : entry{addr, on_use, false, std::move(fn)} {
        watch_list.push_back(&entry);
    }
    Watch(const Watch&) = delete;
    Watch& operator=(const Watch&) = delete;
    ~Watch() {
        watch_list.erase(std::remove(watch_list.begin(), watch_list.end(), &entry),
                         watch_list.end());
    }
};

inline void fire(const void* addr, bool on_use) {
    if (watch_list.empty()) return;
    FnRef who = current_fn();
    std::vector<WatchEntry*> snapshot = watch_list;
    for (WatchEntry* w : snapshot) {
        if (w->addr != addr || w->on_use != on_use || w->running) continue;
        // A watcher can end the scope of another one while it runs.
        if (std::find(watch_list.begin(), watch_list.end(), w) == watch_list.end()) continue;
        struct Running {
            WatchEntry* w;
            explicit Running(WatchEntry* e) : w(e) { w->running = true; }
            ~Running() { w->running = false; }
        } running(w);
        w->fn(who);
    }
}

inline void changed(const void* addr) { fire(addr, false); }
inline void used(const void* addr) { fire(addr, true); }

template <class T, class = void>
struct is_object : std::false_type {};

template <class T>
struct is_object<T, std::void_t<decltype(T::kc_object)>> : std::true_type {};

template <class T>
inline constexpr bool is_object_v = is_object<std::decay_t<T>>::value;

inline String to_str(const String& value) { return value; }
inline String to_str(const char* value) { return String(value); }
inline String to_str(bool value) { return String(value ? "true" : "false"); }
inline String to_str(char value) { return String(std::string(1, value)); }

template <class T, std::enable_if_t<std::is_arithmetic_v<T> && !std::is_same_v<T, bool> &&
                                        !std::is_same_v<T, char>, int> = 0>
String to_str(T value) {
    if constexpr (std::is_floating_point_v<T>) {
        std::ostringstream stream;
        stream << std::setprecision(15) << value;
        return String(stream.str());
    } else {
        return String(std::to_string(value));
    }
}

template <class T>
String to_str(const std::vector<T>& value);
template <class T, std::size_t N>
String to_str(const std::array<T, N>& value);

template <class T>
String to_str(const std::vector<T>& value) {
    std::string out = "[";
    bool first = true;
    for (const auto& item : value) {
        if (!first) out += ", ";
        first = false;
        out += to_str(item).data;
    }
    out += "]";
    return String(out);
}

template <class T, std::size_t N>
String to_str(const std::array<T, N>& value) {
    std::string out = "[";
    for (std::size_t i = 0; i < N; ++i) {
        if (i) out += ", ";
        out += to_str(value[i]).data;
    }
    out += "]";
    return String(out);
}

struct Any;

// Template on purpose: template argument deduction never applies implicit
// conversions, so to_str(String) can't consider this overload by converting
// String -> Any. A plain `to_str(const Any&)` made Any's constructor check
// recurse into itself forever.
template <class A, std::enable_if_t<std::is_same_v<A, Any>, int> = 0>
String to_str(const A& value);

struct Any {
    std::string text;
    template <class T, std::enable_if_t<!std::is_same_v<std::decay_t<T>, Any>, int> = 0,
              class = decltype(to_str(std::declval<const T&>()))>
    Any(const T& value) : text(to_str(value).data) {}
};

template <class A, std::enable_if_t<std::is_same_v<A, Any>, int>>
String to_str(const A& value) { return String(value.text); }

template <class... Ts>
String to_str(const std::variant<Ts...>& value) {
    return std::visit([](const auto& item) { return to_str(item); }, value);
}

inline bool truthy(bool value) { return value; }

template <class T>
bool truthy(const T&) {
    return true;
}

template <class A, class B>
bool same(const A& a, const B& b) {
    if constexpr (std::is_same_v<A, B>) {
        return &a == &b;
    } else {
        return false;
    }
}

template <class T>
struct is_seq : std::false_type {};
template <class T, class A>
struct is_seq<std::vector<T, A>> : std::true_type {};
template <class T, std::size_t N>
struct is_seq<std::array<T, N>> : std::true_type {};
template <class T>
inline constexpr bool is_seq_v = is_seq<std::decay_t<T>>::value;

// Structural equality: Vectors and Arrays are compared element by element, so
// the element types may differ in width or signedness (uint32 vs Int) and an
// empty literal `[]` can be compared with any Vector.
template <class A, class B>
bool eq(const A& a, const B& b) {
    if constexpr (is_seq_v<A> && is_seq_v<B>) {
        if (a.size() != b.size()) return false;
        for (std::size_t i = 0; i < a.size(); ++i) {
            if (!eq(a[i], b[i])) return false;
        }
        return true;
    } else {
        return a == b;
    }
}

template <class C, class T>
bool has(const C& collection, const T& item) {
    if constexpr (is_object_v<C>) {
        for (const auto& key : C::keys()) {
            if (key == to_str(item)) return true;
        }
        return false;
    } else if constexpr (std::is_same_v<C, String>) {
        return collection.data.find(to_str(item).data) != std::string::npos;
    } else {
        for (const auto& element : collection) {
            if (element == item) return true;
        }
        return false;
    }
}

template <class C, class I>
auto& at(C& container, I index) {
    if (index < 0 || static_cast<std::size_t>(index) >= container.size()) {
        fatal("index " + std::to_string(index) + " is out of range");
    }
    return container[index];
}

template <class T>
T& lv(T&& value) {
    return value;
}

template <class To>
bool parse_number(const std::string& raw, To& out) {
    const char* blanks = " \t\r\n";
    std::size_t begin = raw.find_first_not_of(blanks);
    if (begin == std::string::npos) return false;
    std::size_t end = raw.find_last_not_of(blanks);
    std::string text = raw.substr(begin, end - begin + 1);
    try {
        std::size_t used = 0;
        if constexpr (std::is_floating_point_v<To>) {
            for (char c : text) {
                bool allowed = (c >= '0' && c <= '9') || c == '+' || c == '-' || c == '.' ||
                               c == 'e' || c == 'E';
                if (!allowed) return false;
            }
            double parsed = std::stod(text, &used);
            if (used != text.size()) return false;
            out = static_cast<To>(parsed);
        } else {
            long long parsed = std::stoll(text, &used);
            if (used != text.size()) return false;
            long double wide = static_cast<long double>(parsed);
            if (wide < static_cast<long double>(std::numeric_limits<To>::lowest()) ||
                wide > static_cast<long double>(std::numeric_limits<To>::max())) {
                return false;
            }
            out = static_cast<To>(parsed);
        }
        return true;
    } catch (...) {
        return false;
    }
}

template <class To, class From>
To convert(const From& value) {
    if constexpr (std::is_same_v<To, String>) {
        return to_str(value);
    } else if constexpr (std::is_same_v<To, bool>) {
        return truthy(value);
    } else if constexpr (std::is_arithmetic_v<To> && std::is_same_v<From, String>) {
        To result{};
        if (!parse_number<To>(value.data, result)) {
            fatal("cannot convert '" + value.data + "' to a number");
        }
        return result;
    } else if constexpr (std::is_arithmetic_v<To> && std::is_arithmetic_v<From>) {
        return static_cast<To>(value);
    } else {
        return To(value);
    }
}

template <class To, class From>
bool could_convert(const From& value) {
    constexpr bool from_text = std::is_same_v<From, String>;
    constexpr bool from_scalar = std::is_arithmetic_v<From>;
    if constexpr (!from_text && !from_scalar) {
        return std::is_same_v<To, From>;
    } else if constexpr (std::is_same_v<To, String> || std::is_same_v<To, bool>) {
        return true;
    } else if constexpr (std::is_arithmetic_v<To>) {
        if constexpr (from_scalar) {
            return true;
        } else {
            To parsed{};
            return parse_number<To>(value.data, parsed);
        }
    } else {
        return std::is_same_v<To, From>;
    }
}

template <class A, class B>
auto div(A a, B b) {
    if (b == 0) fatal("division by zero");
    if constexpr (std::is_integral_v<A> && std::is_integral_v<B> && std::is_signed_v<A> &&
                  std::is_signed_v<B> && sizeof(A) >= sizeof(int)) {
        if (b == -1 && a == std::numeric_limits<A>::min()) fatal("integer overflow in division");
    }
    return a / b;
}

template <class A, class B>
auto rem(A a, B b) {
    if (b == 0) fatal("division by zero");
    if constexpr (std::is_signed_v<A> && std::is_signed_v<B>) {
        if (b == -1) return static_cast<decltype(a % b)>(0);
    }
    return a % b;
}

template <class A, class B>
auto shl(A a, B b) {
    if (b < 0 || static_cast<unsigned long long>(b) >= sizeof(A) * 8) {
        fatal("shift count " + std::to_string(b) + " is out of range");
    }
    using U = std::make_unsigned_t<A>;
    return static_cast<A>(static_cast<U>(a) << b);
}

template <class A, class B>
auto shr(A a, B b) {
    if (b < 0 || static_cast<unsigned long long>(b) >= sizeof(A) * 8) {
        fatal("shift count " + std::to_string(b) + " is out of range");
    }
    return a >> b;
}

template <class T>
T in_range(T value, long long low, long long high) {
    if (value < low || value > high) {
        fatal("value " + to_str(value).data + " is out of range [" + std::to_string(low) + ", " +
              std::to_string(high) + "]");
    }
    return value;
}

inline void sleep_ms(long long milliseconds) {
    if (milliseconds > 0) {
        std::this_thread::sleep_for(std::chrono::milliseconds(milliseconds));
    }
}

inline long long unit_ms(const String& unit) {
    if (unit.data == "milliseconds" || unit.data == "ms") return 1;
    if (unit.data == "centiseconds" || unit.data == "centeseconds") return 10;
    if (unit.data == "deciseconds") return 100;
    if (unit.data == "seconds") return 1000;
    if (unit.data == "minutes") return 60000;
    fatal("unknown time unit '" + unit.data + "'");
}

}  // namespace kc
"####;

pub fn generate(loaded: &Loaded, sema: &SemaResult) -> String {
    let mut emitter = Gen::new(sema);
    for unit in &loaded.units {
        emitter.watch_assign.extend(unit.program.watch.assigned.iter().cloned());
        emitter.watch_use.extend(unit.program.watch.used.iter().cloned());
    }
    emitter.track_use = !emitter.watch_use.is_empty();
    let mut protos = String::new();
    let mut globals = String::new();
    let mut defs = String::new();
    for unit in &loaded.units {
        emitter.unit(unit, &loaded.units, &mut protos, &mut globals, &mut defs);
    }
    let mut text = String::new();
    let mut includes: Vec<String> = RUNTIME_INCLUDES.iter().map(|s| s.to_string()).collect();
    for extra in &loaded.includes {
        if !includes.contains(extra) {
            includes.push(extra.clone());
        }
    }
    for include in &includes {
        text.push_str(&format!("#include <{}>\n", include));
    }
    text.push('\n');
    let max_depth = loaded
        .units
        .iter()
        .find(|unit| matches!(unit.kind, UnitKind::Main))
        .and_then(|unit| unit.program.settings.max_call_depth.as_ref())
        .map_or(DEFAULT_MAX_CALL_DEPTH, |setting| setting.value);
    text.push_str(&format!("#define KC_MAX_CALL_DEPTH {}LL\n\n", max_depth));
    if emitter.track_use {
        text.push_str("#define KC_TRACK_USAGE 1\n\n");
    }
    // Everything except `main` lives in an anonymous namespace. That gives every
    // function and global internal linkage, so the C++ compiler can drop whatever
    // the program never calls (the unused parts of the runtime and of system
    // modules) even when it only emits assembly with `-S`.
    text.push_str("namespace {\n\n");
    text.push_str(RUNTIME);
    text.push('\n');
    for native in &loaded.natives {
        // The part of a native file before its first top-level `namespace`
        // (`#include`s, `extern` declarations) must stay outside the anonymous
        // namespace, so the block is closed and reopened around it. Reopening
        // `namespace {` in the same file continues the same namespace.
        let (preamble, body) = split_native(&native.source);
        text.push_str(&format!("}}  // namespace\n\n// native module '{}'\n", native.name));
        text.push_str(preamble);
        text.push_str("\nnamespace {\n");
        text.push_str(body);
        text.push('\n');
    }
    for definition in &emitter.structs {
        text.push_str(definition);
        text.push('\n');
    }
    text.push_str(&protos);
    text.push('\n');
    text.push_str(&globals);
    text.push('\n');
    text.push_str(&defs);
    text.push('\n');
    text.push_str("}  // namespace\n\n");
    text.push_str(&emitter.entry_point());
    text
}

/// Splits a native C++ source into the code before its first top-level
/// `namespace` line (includes, `extern` declarations) and the rest.
fn split_native(source: &str) -> (&str, &str) {
    let mut offset = 0;
    for line in source.split_inclusive('\n') {
        if line.starts_with("namespace ") || line.starts_with("namespace{") {
            return (&source[..offset], &source[offset..]);
        }
        offset += line.len();
    }
    (source, "")
}

struct UuidGen {
    state: u64,
}

impl UuidGen {
    fn new() -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0x9E37_79B9_7F4A_7C15);
        UuidGen {
            state: nanos ^ (u64::from(std::process::id()) << 32),
        }
    }

    fn next(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn uuid(&mut self) -> String {
        let high = (self.next() & 0xFFFF_FFFF_FFFF_0FFF) | 0x4000;
        let low = (self.next() & 0x3FFF_FFFF_FFFF_FFFF) | 0x8000_0000_0000_0000;
        format!("{:016x}{:016x}", high, low)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum CtrlKind {
    Loop,
    Other,
}

#[derive(Clone)]
struct Ctrl {
    id: usize,
    label: Option<String>,
    kind: CtrlKind,
}

struct Gen<'a> {
    sema: &'a SemaResult,
    file: usize,
    uuid: UuidGen,
    structs: Vec<String>,
    struct_names: HashMap<String, String>,
    pre: Vec<String>,
    out: String,
    indent: usize,
    ctrl: Vec<Ctrl>,
    next_id: usize,
    in_fn: bool,
    ns: Vec<String>,
    module_name: Option<String>,
    repeat_idx: Vec<Option<String>>,
    out_var: Option<String>,
    used_labels: HashSet<usize>,
    flag_loops: HashSet<usize>,
    hoisted: String,
    autoexec: Vec<String>,
    exit_name: Option<String>,
    main_name: Option<String>,
    watch_assign: HashSet<String>,
    watch_use: HashSet<String>,
    track_use: bool,
}

fn mangle(name: &str) -> String {
    format!("k_{}", name)
}

fn cpp_string(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\{:03o}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn cpp_char(c: char) -> String {
    match c {
        '\\' => "'\\\\'".to_string(),
        '\'' => "'\\''".to_string(),
        '\n' => "'\\n'".to_string(),
        '\r' => "'\\r'".to_string(),
        '\t' => "'\\t'".to_string(),
        '\0' => "'\\0'".to_string(),
        c if c.is_ascii() && !c.is_control() => format!("'{}'", c),
        _ => "'?'".to_string(),
    }
}

fn int_type(min: Option<i64>, max: Option<i64>, unsigned: bool) -> String {
    let (Some(low), Some(high)) = (min, max) else {
        return if unsigned {
            "unsigned long long".to_string()
        } else {
            "long long".to_string()
        };
    };
    if unsigned {
        let name = match high {
            h if h <= i64::from(u8::MAX) => "std::uint8_t",
            h if h <= i64::from(u16::MAX) => "std::uint16_t",
            h if h <= i64::from(u32::MAX) => "std::uint32_t",
            _ => "std::uint64_t",
        };
        return name.to_string();
    }
    let fits = |lo: i64, hi: i64| low >= lo && high <= hi;
    let name = if fits(i64::from(i8::MIN), i64::from(i8::MAX)) {
        "std::int8_t"
    } else if fits(i64::from(i16::MIN), i64::from(i16::MAX)) {
        "std::int16_t"
    } else if fits(i64::from(i32::MIN), i64::from(i32::MAX)) {
        "std::int32_t"
    } else {
        "std::int64_t"
    };
    name.to_string()
}

fn float_type(min: Option<f64>, max: Option<f64>) -> String {
    match (min, max) {
        (Some(low), Some(high)) if low.abs() <= 3.0e38 && high.abs() <= 3.0e38 => "float".to_string(),
        _ => "double".to_string(),
    }
}

fn is_generic(ty: &TypeExpr) -> bool {
    ty.contains_auto() || matches!(ty.kind, TypeKind::Function(_) | TypeKind::Object)
}

fn bound_literal(value: i64) -> String {
    match value {
        i64::MIN => "std::numeric_limits<long long>::min()".to_string(),
        i64::MAX => "std::numeric_limits<long long>::max()".to_string(),
        other => format!("{}LL", other),
    }
}

fn auto_return(out: &TypeExpr, params: &[Param]) -> String {
    let generic = |index: usize| format!("std::decay_t<KcT{}>", index);
    if matches!(out.kind, TypeKind::Vector(_)) {
        let first_is_vector = params
            .first()
            .map_or(false, |p| matches!(p.ty.kind, TypeKind::Vector(_)));
        return if first_is_vector {
            generic(0)
        } else {
            format!("std::vector<{}>", generic(0))
        };
    }
    let first_is_vector = params
        .first()
        .map_or(false, |p| matches!(p.ty.kind, TypeKind::Vector(_)));
    if first_is_vector {
        return format!("typename {}::value_type", generic(0));
    }
    let names: Vec<String> = params
        .iter()
        .enumerate()
        .filter(|(_, p)| p.ty.contains_auto() && !p.variadic)
        .map(|(index, _)| generic(index))
        .collect();
    format!("std::common_type_t<{}>", names.join(", "))
}

/// The variable at the root of an assignment target (`x`, `x.a`, `x[i].a`).
fn watch_root(expr: &Expr) -> Option<&str> {
    match &expr.kind {
        ExprKind::Ident(name) => Some(name.as_str()),
        ExprKind::Member(base, _) | ExprKind::Index(base, _) => watch_root(base),
        _ => None,
    }
}

fn is_lvalue(expr: &Expr) -> bool {
    matches!(
        expr.kind,
        ExprKind::Ident(_)
            | ExprKind::Path(_)
            | ExprKind::Local(_)
            | ExprKind::Member(_, _)
            | ExprKind::Index(_, _)
            | ExprKind::Lambda(_)
    )
}

fn is_boolean(expr: &Expr) -> bool {
    match &expr.kind {
        ExprKind::Bool(_)
        | ExprKind::InlineIf { .. }
        | ExprKind::AnyOf { .. }
        | ExprKind::Unary(UnOp::Not, _) => true,
        ExprKind::Binary(op, _, _) => {
            !(matches!(op, BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div | BinOp::Rem)
                || op.is_bitwise())
        }
        _ => false,
    }
}

fn indent_text(text: &str) -> String {
    text.lines()
        .map(|line| {
            if line.is_empty() {
                String::new()
            } else {
                format!("    {}\n", line)
            }
        })
        .collect()
}

fn pipe_stage(stage: &Expr) -> (&Expr, &[Expr]) {
    match &stage.kind {
        ExprKind::Group(items) if !items.is_empty() => (&items[0], &items[1..]),
        ExprKind::Call(callee, args) => (&**callee, args.as_slice()),
        _ => (stage, &[]),
    }
}

impl<'a> Gen<'a> {
    fn new(sema: &'a SemaResult) -> Self {
        Gen {
            sema,
            file: 0,
            uuid: UuidGen::new(),
            structs: Vec::new(),
            struct_names: HashMap::new(),
            pre: Vec::new(),
            out: String::new(),
            indent: 0,
            ctrl: Vec::new(),
            next_id: 0,
            in_fn: false,
            ns: Vec::new(),
            module_name: None,
            repeat_idx: Vec::new(),
            out_var: None,
            used_labels: HashSet::new(),
            flag_loops: HashSet::new(),
            hoisted: String::new(),
            autoexec: Vec::new(),
            exit_name: None,
            main_name: None,
            watch_assign: HashSet::new(),
            watch_use: HashSet::new(),
            track_use: false,
        }
    }

    fn entry_point(&self) -> String {
        let mut text = String::from("int main() {\n");
        if let Some(exit) = &self.exit_name {
            text.push_str(&format!("    kc::exit_hook = {};\n", exit));
        }
        for name in &self.autoexec {
            text.push_str(&format!("    {}();\n", name));
        }
        if let Some(main) = &self.main_name {
            text.push_str(&format!("    {}();\n", main));
        }
        text.push_str("    kc::terminate(0);\n}\n");
        text
    }

    fn new_id(&mut self) -> usize {
        self.next_id += 1;
        self.next_id
    }

    fn line(&mut self, text: &str) {
        for _ in 0..self.indent {
            self.out.push_str("    ");
        }
        self.out.push_str(text);
        self.out.push('\n');
    }

    fn raw(&mut self, text: &str) {
        self.out.push_str(text);
    }

    fn capture(&mut self, build: impl FnOnce(&mut Self)) -> String {
        let saved = std::mem::take(&mut self.out);
        build(self);
        std::mem::replace(&mut self.out, saved)
    }

    fn flush_pre(&mut self) {
        let pending = std::mem::take(&mut self.pre);
        for text in pending {
            self.raw(&text);
        }
    }

    fn take_pre(&mut self) -> String {
        std::mem::take(&mut self.pre).concat()
    }

    fn qualified(&self, name: &str) -> String {
        if self.ns.is_empty() {
            name.to_string()
        } else {
            format!("{}::{}", self.ns.join("::"), name)
        }
    }

    fn wrap_namespace(&self, name: &str, body: &str) -> String {
        if body.trim().is_empty() {
            String::new()
        } else {
            format!("namespace {} {{\n{}}}  // namespace {}\n\n", name, body, name)
        }
    }

    fn unit(&mut self, unit: &Unit, all: &[Unit], protos: &mut String, globals: &mut String, defs: &mut String) {
        self.file = unit.file;
        let unit_ns = match unit.kind {
            UnitKind::Resource => Some(format!("kr_{}", unit.stem)),
            _ => None,
        };
        if let Some(name) = &unit_ns {
            self.ns.push(name.clone());
        }
        let saved_hoist = std::mem::take(&mut self.hoisted);
        let mut p = String::new();
        let mut g = String::new();
        let mut d = String::new();
        for item in &unit.program.items {
            self.item(item, &mut p, &mut g, &mut d);
        }
        let mut head = String::new();
        for import in &unit.imports {
            let Some(getting) = &import.getting else {
                continue;
            };
            let source = &all[import.unit];
            for wanted in getting {
                head.push_str(&format!("using kr_{}::{};\n", source.stem, mangle(&wanted.name)));
            }
        }
        head.push_str(&std::mem::replace(&mut self.hoisted, saved_hoist));
        g.insert_str(0, &head);
        match &unit_ns {
            Some(name) => {
                self.ns.pop();
                protos.push_str(&self.wrap_namespace(name, &p));
                globals.push_str(&self.wrap_namespace(name, &g));
                defs.push_str(&self.wrap_namespace(name, &d));
            }
            None => {
                protos.push_str(&p);
                globals.push_str(&g);
                defs.push_str(&d);
            }
        }
    }

    fn item(&mut self, item: &Item, p: &mut String, g: &mut String, d: &mut String) {
        match &item.kind {
            ItemKind::Func(func) => self.func_item(func, p, d),
            ItemKind::Recipe(recipe) => self.recipe_item(recipe, p, d),
            ItemKind::Module(module) => self.module_item(module, p, g, d),
            ItemKind::Decl(stmt) => {
                self.in_fn = false;
                let text = self.capture(|emitter| emitter.stmt(stmt));
                g.push_str(&text);
            }
        }
    }

    fn module_item(&mut self, module: &ModuleDecl, p: &mut String, g: &mut String, d: &mut String) {
        let namespace = format!("k_{}", module.name);
        self.ns.push(namespace.clone());
        let saved_hoist = std::mem::take(&mut self.hoisted);
        let saved_module = self.module_name.replace(module.name.clone());
        let mut module_protos = String::new();
        let mut module_globals = String::new();
        let mut module_defs = String::new();
        self.in_fn = false;
        for field in module.public.iter().chain(module.local.iter()) {
            let ty = self.decl_type(&field.ty, field.span);
            let value = self.value_for(&ty, &field.value);
            module_globals.push_str(&self.take_pre());
            module_globals.push_str(&format!("{} {} = {};\n", ty, mangle(&field.name), value));
        }
        for func in &module.funcs {
            self.func_item(func, &mut module_protos, &mut module_defs);
        }
        for recipe in &module.recipes {
            self.recipe_item(recipe, &mut module_protos, &mut module_defs);
        }
        let hoisted = std::mem::replace(&mut self.hoisted, saved_hoist);
        module_globals.insert_str(0, &hoisted);
        self.ns.pop();
        self.module_name = saved_module;
        p.push_str(&self.wrap_namespace(&namespace, &module_protos));
        g.push_str(&self.wrap_namespace(&namespace, &module_globals));
        d.push_str(&self.wrap_namespace(&namespace, &module_defs));
    }

    fn func_item(&mut self, func: &FuncDecl, p: &mut String, d: &mut String) {
        let name = match func.role {
            FuncRole::Main => "kc_main".to_string(),
            FuncRole::AutoExec => format!("kc_autoexec_{}", self.autoexec.len()),
            FuncRole::Exit => "kc_exit".to_string(),
            FuncRole::Plain => mangle(func.name.as_deref().unwrap_or("anonymous")),
        };
        let qualified = self.qualified(&name);
        match func.role {
            FuncRole::Main => self.main_name = Some(qualified),
            FuncRole::AutoExec => self.autoexec.push(qualified),
            FuncRole::Exit => self.exit_name = Some(qualified),
            FuncRole::Plain => {}
        }
        let display = match func.role {
            FuncRole::Main => "main",
            FuncRole::AutoExec => "autoExec",
            FuncRole::Exit => "exit",
            FuncRole::Plain => func.name.as_deref().unwrap_or("anonymous"),
        };
        let who = self.fn_ref_text(display, func.span);
        let (proto, def) = self.callable(&name, &func.params, "void", &func.body, None, &who);
        p.push_str(&proto);
        d.push_str(&def);
    }

    fn recipe_item(&mut self, recipe: &RecipeDecl, p: &mut String, d: &mut String) {
        let ret = if recipe.out_ty.contains_auto() {
            auto_return(&recipe.out_ty, &recipe.params)
        } else {
            self.type_text(&recipe.out_ty)
        };
        let out = (ret.clone(), mangle(&recipe.out_name));
        let who = self.fn_ref_text(&recipe.name, recipe.span);
        let (proto, def) = self.callable(&mangle(&recipe.name), &recipe.params, &ret, &recipe.body, Some(out), &who);
        p.push_str(&proto);
        d.push_str(&def);
    }

    fn callable(
        &mut self,
        name: &str,
        params: &[Param],
        ret: &str,
        body: &Block,
        out: Option<(String, String)>,
        who: &str,
    ) -> (String, String) {
        let mut templates = Vec::new();
        let mut decls = Vec::new();
        let mut prelude = Vec::new();
        for (index, param) in params.iter().enumerate() {
            let var = mangle(&param.name);
            if param.variadic {
                templates.push("class... KcArgs".to_string());
                decls.push("KcArgs&&... kc_args".to_string());
                if matches!(param.ty.kind, TypeKind::Auto) {
                    prelude.push(format!("std::vector<kc::Any> {}{{kc::Any(kc_args)...}};", var));
                } else {
                    let element = self.type_text(&param.ty);
                    prelude.push(format!(
                        "std::vector<{element}> {var}{{static_cast<{element}>(kc_args)...}};"
                    ));
                }
                continue;
            }
            let reference = if param.ty.is_ref { "&" } else { "" };
            if is_generic(&param.ty) {
                let generic = format!("KcT{}", index);
                templates.push(format!("class {}", generic));
                decls.push(format!("{}{} {}", generic, reference, var));
            } else {
                let ty = self.type_text(&param.ty);
                decls.push(format!("{}{} {}", ty, reference, var));
            }
        }
        let header = if templates.is_empty() {
            String::new()
        } else {
            format!("template <{}>\n", templates.join(", "))
        };
        let signature = format!("{}{} {}({})", header, ret, name, decls.join(", "));
        let saved_in_fn = std::mem::replace(&mut self.in_fn, true);
        let saved_ctrl = std::mem::take(&mut self.ctrl);
        let saved_repeat = std::mem::take(&mut self.repeat_idx);
        let saved_out = std::mem::replace(&mut self.out_var, out.as_ref().map(|(_, var)| var.clone()));
        let saved_indent = std::mem::replace(&mut self.indent, 1);
        let guard = self.guard_line(who);
        let mut text = self.capture(|emitter| {
            emitter.line(&guard);
            for line in &prelude {
                emitter.line(line);
            }
            if let Some((ty, var)) = &out {
                emitter.line(&format!("{} {}{{}};", ty, var));
            }
            emitter.block_stmts(body);
            if let Some((_, var)) = &out {
                emitter.line(&format!("return {};", var));
            }
        });
        self.indent = saved_indent;
        self.out_var = saved_out;
        self.repeat_idx = saved_repeat;
        self.ctrl = saved_ctrl;
        self.in_fn = saved_in_fn;
        text.insert_str(0, &format!("{} {{\n", signature));
        text.push_str("}\n\n");
        (format!("{};\n", signature), text)
    }

    fn block_stmts(&mut self, block: &Block) {
        for stmt in &block.stmts {
            self.stmt(stmt);
        }
    }

    fn type_text(&mut self, ty: &TypeExpr) -> String {
        match &ty.kind {
            TypeKind::Int { min, max } => int_type(*min, *max, false),
            TypeKind::Float { min, max } => float_type(*min, *max),
            TypeKind::Unsigned(inner) => match &inner.kind {
                TypeKind::Int { min, max } => int_type(*min, *max, true),
                _ => "double".to_string(),
            },
            TypeKind::Bool => "bool".to_string(),
            TypeKind::Char => "char".to_string(),
            TypeKind::Str { .. } => "kc::String".to_string(),
            TypeKind::Array(inner, size) => format!("std::array<{}, {}>", self.type_text(inner), size),
            TypeKind::Vector(inner) => format!("std::vector<{}>", self.type_text(inner)),
            TypeKind::Union(members) => {
                let names: Vec<String> = members.iter().map(|m| self.type_text(m)).collect();
                format!("std::variant<{}>", names.join(", "))
            }
            TypeKind::Preparing(inner) => self.type_text(inner),
            TypeKind::Function(_) | TypeKind::Object | TypeKind::Auto => "auto".to_string(),
            TypeKind::Void => "void".to_string(),
        }
    }

    fn ty_text(&mut self, ty: &Ty) -> String {
        match ty {
            Ty::Int => "long long".to_string(),
            Ty::Float => "double".to_string(),
            Ty::Bool => "bool".to_string(),
            Ty::Char => "char".to_string(),
            Ty::Str => "kc::String".to_string(),
            Ty::Void => "void".to_string(),
            Ty::Unknown | Ty::Function(..) => "auto".to_string(),
            Ty::Array(inner, size) => {
                let inner = self.ty_text(inner);
                if inner == "auto" {
                    return inner;
                }
                format!("std::array<{}, {}>", inner, size)
            }
            Ty::Vector(inner) => {
                let inner = self.ty_text(inner);
                if inner == "auto" {
                    return inner;
                }
                format!("std::vector<{}>", inner)
            }
            Ty::Union(members) => {
                let names: Vec<String> = members.iter().map(|m| self.ty_text(m)).collect();
                format!("std::variant<{}>", names.join(", "))
            }
            Ty::Object(fields) => {
                let mut resolved = Vec::new();
                for (name, ty) in fields {
                    resolved.push((name.clone(), self.field_text(ty)));
                }
                self.object_struct(&resolved)
            }
        }
    }

    /// The C++ type of an object member. Functions cannot be `auto` there, so
    /// they become `std::function` built from the lambda that defined them.
    fn field_text(&mut self, ty: &Ty) -> String {
        match ty {
            Ty::Function(_, id) => {
                let lambda = id.0.and_then(|key| self.sema.lambdas.get(&key).cloned());
                match lambda {
                    Some(lambda) => self.field_fn_text(&lambda),
                    None => "auto".to_string(),
                }
            }
            other => self.ty_text(other),
        }
    }

    fn field_fn_text(&mut self, lambda: &Lambda) -> String {
        let mut params = Vec::new();
        for param in &lambda.params {
            let reference = if param.ty.is_ref { "&" } else { "" };
            params.push(format!("{}{}", self.type_text(&param.ty), reference));
        }
        format!("std::function<{}({})>", self.type_text(&lambda.ret), params.join(", "))
    }

    fn decl_type(&mut self, ty: &TypeExpr, name_span: crate::diagnostics::Span) -> String {
        match ty.kind {
            TypeKind::Auto | TypeKind::Object => match self.sema.auto_types.get(&(self.file, name_span)) {
                Some(found) => {
                    let found = found.clone();
                    self.ty_text(&found)
                }
                None => "auto".to_string(),
            },
            _ => self.type_text(ty),
        }
    }

    fn object_struct(&mut self, fields: &[(String, String)]) -> String {
        let signature = fields
            .iter()
            .map(|(name, ty)| format!("{} {}", ty, name))
            .collect::<Vec<_>>()
            .join(";");
        if let Some(name) = self.struct_names.get(&signature) {
            return name.clone();
        }
        let name = format!("KcObject{}", self.struct_names.len());
        let mut text = format!("struct {} {{\n", name);
        for (field, ty) in fields {
            text.push_str(&format!("    {} {};\n", ty, mangle(field)));
        }
        let keys: Vec<String> = fields
            .iter()
            .map(|(field, _)| format!("kc::String({})", cpp_string(field)))
            .collect();
        text.push_str("    static constexpr bool kc_object = true;\n");
        text.push_str(&format!(
            "    static std::vector<kc::String> keys() {{ return {{{}}}; }}\n}};\n",
            keys.join(", ")
        ));
        self.structs.push(text);
        self.struct_names.insert(signature, name.clone());
        name
    }

    fn value_for(&mut self, ty: &str, value: &Expr) -> String {
        if let (ExprKind::Array(items), true) = (&value.kind, ty != "auto") {
            let rendered: Vec<String> = items.iter().map(|item| self.expr(item)).collect();
            return format!("{{{}}}", rendered.join(", "));
        }
        self.expr(value)
    }

    fn checked(&self, expr: &Expr, text: String) -> String {
        match self.sema.range_checks.get(&(self.file, expr.span)) {
            Some(&(low, high)) if !text.starts_with('{') => format!(
                "kc::in_range({}, {}, {})",
                text,
                bound_literal(low),
                bound_literal(high)
            ),
            _ => text,
        }
    }

    fn call_args(&mut self, key: crate::diagnostics::Span, args: &[Expr]) -> Vec<String> {
        let mut rendered: Vec<String> = args.iter().map(|a| self.arg(a)).collect();
        let defaults = self
            .sema
            .call_defaults
            .get(&(self.file, key))
            .cloned()
            .unwrap_or_default();
        for default in &defaults {
            rendered.push(self.arg(default));
        }
        rendered
    }

    fn cond(&mut self, expr: &Expr) -> String {
        let text = self.expr(expr);
        if is_boolean(expr) {
            text
        } else {
            format!("kc::truthy({})", text)
        }
    }

    fn arg(&mut self, expr: &Expr) -> String {
        let text = self.expr(expr);
        let checked = self.checked(expr, text.clone());
        if is_lvalue(expr) && checked == text {
            text
        } else {
            format!("kc::lv({})", checked)
        }
    }

    fn fn_ref_text(&self, name: &str, span: crate::diagnostics::Span) -> String {
        format!(
            "kc::FnRef{{{}, {}, {}, {}}}",
            cpp_string(name),
            self.file,
            span.line,
            span.col
        )
    }

    /// A function with no declaration to point at (a lambda expression, a `watch` body).
    fn anonymous_fn_ref(&mut self, name: &str, kind: i32) -> String {
        let id = self.new_id();
        format!("kc::FnRef{{{}, {}, {}, 0}}", cpp_string(name), kind, id)
    }

    fn guard_line(&self, who: &str) -> String {
        if self.track_use {
            format!("kc::CallGuard kc_guard({});", who)
        } else {
            "kc::CallGuard kc_guard;".to_string()
        }
    }

    fn lambda_text(&mut self, lambda: &Lambda, name: &str, who: &str) -> String {
        let capture = if self.in_fn { "&" } else { "" };
        let pad = "    ".repeat(self.indent);
        let mut params = Vec::new();
        for param in &lambda.params {
            let reference = if param.ty.is_ref { "&" } else { "" };
            let ty = if is_generic(&param.ty) {
                "auto".to_string()
            } else {
                self.type_text(&param.ty)
            };
            params.push(format!("{}{} {}", ty, reference, mangle(&param.name)));
        }
        let ret = match lambda.ret.kind {
            TypeKind::Auto => String::new(),
            _ => format!(" -> {}", self.type_text(&lambda.ret)),
        };
        let saved_in_fn = std::mem::replace(&mut self.in_fn, true);
        let saved_ctrl = std::mem::take(&mut self.ctrl);
        let saved_repeat = std::mem::take(&mut self.repeat_idx);
        let saved_out = self.out_var.take();
        self.indent += 1;
        let guard = self.guard_line(who);
        let body = self.capture(|emitter| {
            emitter.line(&guard);
            emitter.block_stmts(&lambda.body);
        });
        self.indent -= 1;
        self.out_var = saved_out;
        self.repeat_idx = saved_repeat;
        self.ctrl = saved_ctrl;
        self.in_fn = saved_in_fn;
        format!(
            "{pad}auto {name} = [{capture}]({params}){ret} {{\n{body}{pad}}};\n",
            params = params.join(", ")
        )
    }

    fn stmt(&mut self, stmt: &Stmt) {
        match &stmt.kind {
            StmtKind::Define {
                name,
                name_span,
                ty,
                init,
                vis,
                ..
            } => {
                let mut cpp = self.decl_type(ty, *name_span);
                let hoist = *vis == Vis::Public && self.in_fn;
                let inferred = matches!(ty.kind, TypeKind::Auto | TypeKind::Object);
                if !hoist && inferred && matches!(init.kind, ExprKind::Object(_)) {
                    cpp = "auto".to_string();
                }
                let value = self.value_for(&cpp, init);
                let value = self.checked(init, value);
                let var = mangle(name);
                self.flush_pre();
                if hoist {
                    self.hoisted.push_str(&format!("{} {};\n", cpp, var));
                    self.line(&format!("{} = {};", var, value));
                } else {
                    self.line(&format!("{} {} = {};", cpp, var, value));
                }
            }
            StmtKind::DefineLambda {
                name,
                name_span,
                lambda,
            } => {
                let who = self.fn_ref_text(name, *name_span);
                let text = self.lambda_text(lambda, &mangle(name), &who);
                self.raw(&text);
            }
            StmtKind::Prepare {
                name,
                name_span: _,
                ty,
                vis,
            } => {
                let cpp = self.type_text(ty);
                let var = mangle(name);
                if *vis == Vis::Public && self.in_fn {
                    self.hoisted.push_str(&format!("{} {}{{}};\n", cpp, var));
                } else {
                    self.line(&format!("{} {}{{}};", cpp, var));
                }
            }
            StmtKind::Assign { target, value } => {
                let target_text = if self.watch_use.is_empty() {
                    self.expr(target)
                } else {
                    self.target_expr(target)
                };
                // An array literal has no type of its own: build it with the type
                // of the target so `x = [];` and `x = ["a"];` convert correctly.
                let value_text = if let ExprKind::Array(items) = &value.kind {
                    let rendered: Vec<String> = items.iter().map(|item| self.expr(item)).collect();
                    format!(
                        "std::decay_t<decltype({})>{{{}}}",
                        target_text,
                        rendered.join(", ")
                    )
                } else {
                    let text = self.expr(value);
                    self.checked(value, text)
                };
                self.flush_pre();
                self.line(&format!("{} = {};", target_text, value_text));
                if let Some(root) = watch_root(target) {
                    if self.watch_assign.contains(root) {
                        let place = self.ident(root);
                        self.line(&format!("kc::changed(&{});", place));
                    }
                }
            }
            StmtKind::Watch {
                var,
                on_use,
                lambda,
                ..
            } => {
                let who = self.anonymous_fn_ref(&format!("watch {}", var), -3);
                let id = self.new_id();
                let callback = format!("kc_watch_cb_{}", id);
                let text = self.lambda_text(lambda, &callback, &who);
                self.raw(&text);
                let place = self.ident(var);
                if *on_use {
                    self.line(&format!("kc::Watch kc_watch_{}(&{}, true, {});", id, place, callback));
                } else {
                    self.line(&format!(
                        "kc::Watch kc_watch_{}(&{}, false, [&](const kc::FnRef&) {{ {}(); }});",
                        id, place, callback
                    ));
                }
            }
            StmtKind::Expr(expr) => {
                let text = self.expr(expr);
                self.flush_pre();
                self.line(&format!("{};", text));
            }
            StmtKind::If {
                branches,
                otherwise,
                label,
            } => self.if_stmt(branches, otherwise, label),
            StmtKind::While { cond, body, label } => {
                let cond = self.cond(cond);
                self.flush_pre();
                let id = self.new_id();
                self.emit_loop(id, label, Vec::new(), format!("while ({}) {{", cond), Vec::new(), "}".to_string(), body);
            }
            StmtKind::For {
                var,
                iter,
                body,
                label,
                ..
            } => {
                let mut iterable = self.expr(iter);
                if self.sema.object_iterations.contains(&(self.file, stmt.span)) {
                    iterable = format!("std::decay_t<decltype({})>::keys()", iterable);
                }
                self.flush_pre();
                let id = self.new_id();
                let header = format!("for (auto& {} : {}) {{", mangle(var), iterable);
                self.emit_loop(id, label, Vec::new(), header, Vec::new(), "}".to_string(), body);
            }
            StmtKind::Repeat {
                count,
                alias,
                body,
                until,
            } => self.repeat_stmt(count, alias, body, until),
            StmtKind::Select {
                is_match,
                value,
                cases,
                default,
                label,
            } => self.select_stmt(*is_match, value, cases, default, label),
            StmtKind::Drop(target) => self.drop_stmt(target),
            StmtKind::Skip => {
                if self.ctrl.iter().any(|c| c.kind == CtrlKind::Loop) {
                    self.line("continue;");
                }
            }
            StmtKind::Return(value) => {
                let text = self.expr(value);
                self.flush_pre();
                self.line(&format!("return {};", text));
            }
            StmtKind::Deliver => self.func_exit(),
            StmtKind::Await { amount, unit } => {
                let amount = self.expr(amount);
                let text = match unit {
                    Some(unit) => {
                        let unit = self.expr(unit);
                        format!("kc::sleep_ms(static_cast<long long>({}) * kc::unit_ms({}));", amount, unit)
                    }
                    None => format!("kc::sleep_ms(static_cast<long long>({}));", amount),
                };
                self.flush_pre();
                self.line(&text);
            }
            StmtKind::End(code) => {
                let code = match code {
                    Some(code) => self.expr(code),
                    None => "0".to_string(),
                };
                self.flush_pre();
                self.line(&format!("kc::terminate(static_cast<int>({}));", code));
            }
            StmtKind::EndError(message) => {
                let message = self.expr(message);
                self.flush_pre();
                self.line(&format!("kc::terminate_error({});", message));
            }
            StmtKind::EndSuccess => self.line("kc::terminate(0);"),
            StmtKind::TypeTsf { value, ty, name, .. } => {
                let target = self.type_text(ty);
                let value = self.expr(value);
                self.flush_pre();
                self.line(&format!("{} {} = kc::convert<{}>({});", target, mangle(name), target, value));
            }
            StmtKind::CouldTsf { value, ty, name, .. } => {
                let target = self.type_text(ty);
                let value = self.expr(value);
                self.flush_pre();
                self.line(&format!("bool {} = kc::could_convert<{}>({});", mangle(name), target, value));
            }
        }
    }

    fn func_exit(&mut self) {
        match self.out_var.clone() {
            Some(var) => self.line(&format!("return {};", var)),
            None => self.line("return;"),
        }
    }

    fn drop_stmt(&mut self, target: &DropTarget) {
        let depth = self.ctrl.len();
        let index = match target {
            DropTarget::Scope => depth.checked_sub(1),
            DropTarget::Count(count) => depth.checked_sub(*count),
            DropTarget::Func => None,
            DropTarget::Label(name) => self
                .ctrl
                .iter()
                .rposition(|c| c.label.as_deref() == Some(name.as_str())),
        };
        match index {
            None => self.func_exit(),
            Some(position) => {
                let found = self.ctrl[position].clone();
                if position + 1 == depth && found.kind == CtrlKind::Loop {
                    self.line("break;");
                } else {
                    self.used_labels.insert(found.id);
                    self.line(&format!("goto kc_drop_{};", found.id));
                }
            }
        }
    }

    fn emit_loop(
        &mut self,
        id: usize,
        label: &Option<String>,
        before: Vec<String>,
        header: String,
        prologue: Vec<String>,
        closer: String,
        body: &Block,
    ) {
        self.ctrl.push(Ctrl {
            id,
            label: label.clone(),
            kind: CtrlKind::Loop,
        });
        let outer = std::mem::take(&mut self.out);
        let wrapped = !before.is_empty();
        if wrapped {
            self.line("{");
            self.indent += 1;
            for text in &before {
                self.line(text);
            }
        }
        self.line(&header);
        self.indent += 1;
        let body_start = self.out.len();
        for text in &prologue {
            self.line(text);
        }
        self.block_stmts(body);
        let flagged = self.flag_loops.contains(&id);
        if flagged {
            let check = format!("{}if (kc_drop_flag_{}) break;\n", "    ".repeat(self.indent), id);
            self.out.insert_str(body_start, &check);
        }
        self.indent -= 1;
        self.line(&closer);
        if wrapped {
            self.indent -= 1;
            self.line("}");
        }
        let text = std::mem::replace(&mut self.out, outer);
        self.ctrl.pop();
        if flagged {
            self.line("{");
            self.line(&format!("    bool kc_drop_flag_{} = false;", id));
            self.raw(&indent_text(&text));
            self.line("}");
        } else {
            self.raw(&text);
        }
        self.emit_label(id);
    }

    fn emit_label(&mut self, id: usize) {
        if self.used_labels.contains(&id) {
            self.line(&format!("kc_drop_{}:;", id));
        }
    }

    fn repeat_stmt(&mut self, count: &Option<Expr>, alias: &Option<String>, body: &Block, until: &Option<Expr>) {
        let id = self.new_id();
        let name = match alias {
            Some(alias) => mangle(alias),
            None => format!("kc_idx_{}", id),
        };
        let count_text = count.as_ref().map(|c| self.expr(c));
        self.repeat_idx.push(if alias.is_none() { Some(name.clone()) } else { None });
        match (count_text, until) {
            (Some(count), _) => {
                self.flush_pre();
                let header = format!(
                    "for (long long {name} = 0, kc_count_{id} = static_cast<long long>({count}); {name} < kc_count_{id}; ++{name}) {{"
                );
                self.emit_loop(id, &None, Vec::new(), header, Vec::new(), "}".to_string(), body);
            }
            (None, Some(until)) => {
                let cond = self.cond(until);
                self.flush_pre();
                let before = vec![format!("long long {} = 0;", name)];
                let closer = format!("}} while ({} && (++{}, true));", cond, name);
                self.emit_loop(id, &None, before, "do {".to_string(), Vec::new(), closer, body);
            }
            (None, None) => {}
        }
        self.repeat_idx.pop();
    }

    fn if_stmt(&mut self, branches: &[(Expr, Block)], otherwise: &Option<Block>, label: &Option<String>) {
        let mut conds = Vec::new();
        for (cond, _) in branches {
            conds.push(self.cond(cond));
        }
        self.flush_pre();
        let id = self.new_id();
        if label.is_some() {
            self.ctrl.push(Ctrl {
                id,
                label: label.clone(),
                kind: CtrlKind::Other,
            });
        }
        for (index, (_, body)) in branches.iter().enumerate() {
            let keyword = if index == 0 { "if" } else { "} else if" };
            self.line(&format!("{} ({}) {{", keyword, conds[index]));
            self.indent += 1;
            self.block_stmts(body);
            self.indent -= 1;
        }
        if let Some(body) = otherwise {
            self.line("} else {");
            self.indent += 1;
            self.block_stmts(body);
            self.indent -= 1;
        }
        self.line("}");
        if label.is_some() {
            self.ctrl.pop();
            self.emit_label(id);
        }
    }

    fn select_stmt(
        &mut self,
        is_match: bool,
        value: &Expr,
        cases: &[Case],
        default: &Option<Block>,
        label: &Option<String>,
    ) {
        let id = self.new_id();
        let subject = format!("kc_sw_{}", id);
        let value_text = self.expr(value);
        let mut tests = Vec::new();
        for case in cases {
            if is_match {
                tests.push(self.cond(&case.test));
            } else {
                let test = self.expr(&case.test);
                tests.push(format!("{} == {}", subject, test));
            }
        }
        self.flush_pre();
        self.line("{");
        self.indent += 1;
        if !is_match {
            self.line(&format!("const auto {} = {};", subject, value_text));
        }
        self.ctrl.push(Ctrl {
            id,
            label: label.clone(),
            kind: CtrlKind::Other,
        });
        for (index, case) in cases.iter().enumerate() {
            let keyword = if index == 0 { "if" } else { "} else if" };
            self.line(&format!("{} ({}) {{", keyword, tests[index]));
            self.labeled_body(&case.label, &case.body);
        }
        if let Some(body) = default {
            if cases.is_empty() {
                self.line("{");
            } else {
                self.line("} else {");
            }
            self.indent += 1;
            self.block_stmts(body);
            self.indent -= 1;
        }
        if !cases.is_empty() || default.is_some() {
            self.line("}");
        }
        self.ctrl.pop();
        self.indent -= 1;
        self.line("}");
        self.emit_label(id);
    }

    fn labeled_body(&mut self, label: &Option<String>, body: &Block) {
        let id = self.new_id();
        self.ctrl.push(Ctrl {
            id,
            label: label.clone(),
            kind: CtrlKind::Other,
        });
        self.indent += 1;
        let text = self.capture(|emitter| emitter.block_stmts(body));
        self.ctrl.pop();
        if self.used_labels.contains(&id) {
            self.line("{");
            self.raw(&indent_text(&text));
            self.line("}");
            self.emit_label(id);
        } else {
            self.raw(&text);
        }
        self.indent -= 1;
    }

    fn expr(&mut self, expr: &Expr) -> String {
        match &expr.kind {
            ExprKind::Int(value) => format!("{}LL", value),
            ExprKind::Float(value) => format!("{:?}", value),
            ExprKind::Bool(value) => value.to_string(),
            ExprKind::Char(value) => cpp_char(*value),
            ExprKind::Str(text) => format!("kc::String({})", cpp_string(text)),
            ExprKind::Interp(parts) => self.interpolation(parts),
            ExprKind::Ident(name) => self.read_ident(name),
            ExprKind::Path(parts) => parts.iter().map(|p| mangle(p)).collect::<Vec<_>>().join("::"),
            ExprKind::Local(name) => mangle(name),
            ExprKind::Unary(UnOp::Not, inner) => {
                let cond = self.cond(inner);
                format!("(!{})", cond)
            }
            ExprKind::Unary(op, inner) => {
                let text = self.expr(inner);
                match op {
                    UnOp::Neg => format!("(-{})", text),
                    UnOp::BitNot => format!("(~{})", text),
                    UnOp::Not => format!("(!{})", text),
                }
            }
            ExprKind::Binary(op, lhs, rhs) => self.binary(*op, lhs, rhs),
            ExprKind::AnyOf { op, lhs, items } => {
                let subject = self.expr(lhs);
                let var = format!("kc_any_{}", self.uuid.uuid());
                let mut tests = Vec::new();
                for item in items {
                    let rhs = self.operand(*op, item);
                    tests.push(Self::binary_text(*op, &var, &rhs));
                }
                let join = if op.is_negated() { " && " } else { " || " };
                let capture = if self.in_fn { "&" } else { "" };
                format!(
                    "([{}](const auto& {}) {{ return {}; }}({}))",
                    capture,
                    var,
                    tests.join(join),
                    subject
                )
            }
            ExprKind::Call(callee, args) => self.call(expr.span, callee, args),
            ExprKind::Member(base, name) => {
                let base = self.expr(base);
                format!("{}.{}", base, mangle(name))
            }
            ExprKind::Index(base, index) => {
                let base = self.arg(base);
                let index = self.expr(index);
                format!("kc::at({}, {})", base, index)
            }
            ExprKind::Array(items) => {
                if items.is_empty() {
                    return "std::vector<long long>{}".to_string();
                }
                let rendered: Vec<String> = items.iter().map(|item| self.expr(item)).collect();
                format!("std::vector{{{}}}", rendered.join(", "))
            }
            ExprKind::Object(fields) => self.object_literal(expr, fields),
            ExprKind::Lambda(lambda) => {
                let name = format!("kc_lambda_{}", self.uuid.uuid());
                let who = self.anonymous_fn_ref("<lambda>", -2);
                let text = self.lambda_text(lambda, &name, &who);
                self.pre.push(text);
                name
            }
            ExprKind::InlineIf { conds, otherwise } => {
                let mut parts: Vec<String> = conds.iter().map(|c| self.cond(c)).collect();
                if let Some(otherwise) = otherwise {
                    parts.push(self.cond(otherwise));
                }
                format!("({})", parts.join(" || "))
            }
            ExprKind::Pipe(stages) => self.pipe(stages),
            ExprKind::Group(_) => "/* invalid group */".to_string(),
            ExprKind::DropFlag => match self.ctrl.iter().rev().find(|c| c.kind == CtrlKind::Loop) {
                Some(found) => {
                    let id = found.id;
                    self.flag_loops.insert(id);
                    format!("kc_drop_flag_{}", id)
                }
                None => "false".to_string(),
            },
        }
    }

    fn ident(&self, name: &str) -> String {
        if let Some((text, _)) = crate::sema::builtin_constant(name) {
            return text.to_string();
        }
        if name == "__index" {
            if let Some(Some(found)) = self.repeat_idx.iter().rev().find(|entry| entry.is_some()) {
                return found.clone();
            }
        }
        mangle(name)
    }

    fn interpolation(&mut self, parts: &[InterpPart]) -> String {
        let var = format!("kc_str_{}", self.uuid.uuid());
        let capture = if self.in_fn { "&" } else { "" };
        let mut body = format!("std::string {};", var);
        for part in parts {
            match part {
                InterpPart::Text(text) => {
                    body.push_str(&format!(" {} += {};", var, cpp_string(text)));
                }
                InterpPart::Expr(inner) => {
                    let text = self.expr(inner);
                    body.push_str(&format!(" {} += kc::to_str({}).data;", var, text));
                }
            }
        }
        format!("([{}]() {{ {} return kc::String({}); }}())", capture, body, var)
    }

    fn object_literal(&mut self, expr: &Expr, fields: &[ObjField]) -> String {
        let resolved = match self.sema.object_types.get(&(self.file, expr.span)) {
            Some(Ty::Object(found)) => found.clone(),
            _ => Vec::new(),
        };
        let mut layout = Vec::new();
        let mut values = Vec::new();
        for (index, field) in fields.iter().enumerate() {
            let ty = match (&field.ty.kind, resolved.get(index), &field.value.kind) {
                (TypeKind::Function(_), _, ExprKind::Lambda(lambda)) => self.field_fn_text(lambda),
                (TypeKind::Auto, Some((_, found)), _) => self.field_text(found),
                _ => self.type_text(&field.ty),
            };
            values.push(self.value_for(&ty, &field.value));
            layout.push((field.name.clone(), ty));
        }
        let name = self.object_struct(&layout);
        format!("{}{{{}}}", name, values.join(", "))
    }

    fn binary(&mut self, op: BinOp, lhs: &Expr, rhs: &Expr) -> String {
        if matches!(op, BinOp::And | BinOp::Or) {
            let a = self.cond(lhs);
            let b = self.cond(rhs);
            let symbol = if op == BinOp::And { "&&" } else { "||" };
            return format!("({} {} {})", a, symbol, b);
        }
        let a = self.operand(op, lhs);
        let b = self.operand(op, rhs);
        Self::binary_text(op, &a, &b)
    }

    /// An operand of a binary operator. A function compared with `*=` becomes a
    /// `kc::FnRef`, because a C++ function name cannot be passed around as a value.
    fn operand(&mut self, op: BinOp, expr: &Expr) -> String {
        if op == BinOp::Same {
            if let ExprKind::Ident(name) = &expr.kind {
                if let Some((file, span)) = self.sema.fn_refs.get(&(self.file, expr.span)) {
                    return format!(
                        "kc::FnRef{{{}, {}, {}, {}}}",
                        cpp_string(name),
                        file,
                        span.line,
                        span.col
                    );
                }
            }
        }
        self.expr(expr)
    }

    /// A read of a variable. Variables named in `watch ... usage` report the read.
    fn read_ident(&self, name: &str) -> String {
        let text = self.ident(name);
        if self.watch_use.contains(name) {
            format!("(kc::used(&{t}), {t})", t = text)
        } else {
            text
        }
    }

    /// Renders the left side of an assignment: the variable being written is not
    /// "used", but indexes and other expressions inside the target still are.
    fn target_expr(&mut self, expr: &Expr) -> String {
        match &expr.kind {
            ExprKind::Ident(name) => self.ident(name),
            ExprKind::Member(base, name) => {
                let base = self.target_expr(base);
                format!("{}.{}", base, mangle(name))
            }
            ExprKind::Index(base, index) => {
                let mut base_text = self.target_expr(base);
                if !is_lvalue(base) {
                    base_text = format!("kc::lv({})", base_text);
                }
                let index = self.expr(index);
                format!("kc::at({}, {})", base_text, index)
            }
            _ => self.expr(expr),
        }
    }

    fn binary_text(op: BinOp, a: &str, b: &str) -> String {
        match op {
            BinOp::BitAnd => format!("({} & {})", a, b),
            BinOp::BitOr => format!("({} | {})", a, b),
            BinOp::BitXor => format!("({} ^ {})", a, b),
            BinOp::Shl => format!("kc::shl({}, {})", a, b),
            BinOp::Shr => format!("kc::shr({}, {})", a, b),
            BinOp::Add => format!("({} + {})", a, b),
            BinOp::Sub => format!("({} - {})", a, b),
            BinOp::Mul => format!("({} * {})", a, b),
            BinOp::Div => format!("kc::div({}, {})", a, b),
            BinOp::Rem => format!("kc::rem({}, {})", a, b),
            BinOp::Eq => format!("kc::eq({}, {})", a, b),
            BinOp::Ne => format!("(!kc::eq({}, {}))", a, b),
            BinOp::Lt => format!("({} < {})", a, b),
            BinOp::Gt => format!("({} > {})", a, b),
            BinOp::Le => format!("({} <= {})", a, b),
            BinOp::Ge => format!("({} >= {})", a, b),
            BinOp::NLt => format!("(!({} < {}))", a, b),
            BinOp::NGt => format!("(!({} > {}))", a, b),
            BinOp::NLe => format!("(!({} <= {}))", a, b),
            BinOp::NGe => format!("(!({} >= {}))", a, b),
            BinOp::Same => format!("kc::same({}, {})", a, b),
            BinOp::In => format!("kc::has({}, {})", b, a),
            BinOp::Has => format!("kc::has({}, {})", a, b),
            BinOp::NIn => format!("(!kc::has({}, {}))", b, a),
            BinOp::NHas => format!("(!kc::has({}, {}))", a, b),
            BinOp::And | BinOp::Or => unreachable!("handled above"),
        }
    }

    fn call(&mut self, key: crate::diagnostics::Span, callee: &Expr, args: &[Expr]) -> String {
        if let ExprKind::Member(base, name) = &callee.kind {
            if matches!(&base.kind, ExprKind::Ident(root) if root == "__exposed") {
                let module = self.module_name.clone().unwrap_or_default();
                let rendered: Vec<String> = args.iter().map(|a| self.expr(a)).collect();
                return format!("kc_sys_{}::{}({})", module, name, rendered.join(", "));
            }
        }
        let target = self.expr(callee);
        let rendered = self.call_args(key, args);
        format!("{}({})", target, rendered.join(", "))
    }

    fn pipe(&mut self, stages: &[Expr]) -> String {
        let Some((last, rest)) = stages.split_last() else {
            return String::new();
        };
        let mut acc = self.arg(last);
        let mut acc_is_lvalue = is_lvalue(last);
        for stage in rest.iter().rev() {
            let (callee, extra) = pipe_stage(stage);
            let first = if acc_is_lvalue {
                acc.clone()
            } else {
                format!("kc::lv({})", acc)
            };
            let mut rendered = vec![first];
            rendered.extend(self.call_args(stage.span, extra));
            let target = self.expr(callee);
            acc = format!("{}({})", target, rendered.join(", "));
            acc_is_lvalue = false;
        }
        acc
    }
}
