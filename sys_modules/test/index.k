main module test {
    func check(Bool& condition, String& note = "") {
        __exposed.check(condition, note);
    }

    func fail(String& note = "") {
        __exposed.fail(note);
    }

    func equal(auto a, auto b, String& note = "") {
        __exposed.equal(a, b, note);
    }

    func notEqual(auto a, auto b, String& note = "") {
        __exposed.notEqual(a, b, note);
    }

    func approx(auto a, auto b, auto tolerance = 0.000001, String& note = "") {
        __exposed.approx(a, b, tolerance, note);
    }

    func notice(String& message) {
        __exposed.notice(message);
    }
}
