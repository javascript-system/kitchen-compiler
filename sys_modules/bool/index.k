main module bool {
    recipe toString[String res] (Bool& value) {
        res = __exposed.toString(value);
        deliver;
    }

    recipe parse[Bool res] (String& text) {
        res = __exposed.parse(text);
        deliver;
    }

    recipe isBool[Bool res] (String& text) {
        res = __exposed.isBool(text);
        deliver;
    }

    recipe toInt[Int res] (Bool& value) {
        res = __exposed.toInt(value);
        deliver;
    }

    recipe exclusive[Bool res] (Bool& a, Bool& b) {
        res = __exposed.exclusive(a, b);
        deliver;
    }

    recipe countTrue[Int res] (Vector<Bool>& items) {
        res = __exposed.countTrue(items);
        deliver;
    }

    recipe anyTrue[Bool res] (Vector<Bool>& items) {
        res = __exposed.anyTrue(items);
        deliver;
    }

    recipe allTrue[Bool res] (Vector<Bool>& items) {
        res = __exposed.allTrue(items);
        deliver;
    }
}
