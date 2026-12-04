main module int {
    recipe toString[String res] (Int& value) {
        res = __exposed.toString(value);
        deliver;
    }

    recipe toBase[String res] (Int& value, Int& base) {
        res = __exposed.toBase(value, base);
        deliver;
    }

    recipe toHex[String res] (Int& value) {
        res = __exposed.toHex(value);
        deliver;
    }

    recipe toBin[String res] (Int& value) {
        res = __exposed.toBin(value);
        deliver;
    }

    recipe parseBase[Int res] (String& text, Int& base) {
        res = __exposed.parseBase(text, base);
        deliver;
    }

    recipe isEven[Bool res] (Int& value) {
        res = __exposed.isEven(value);
        deliver;
    }

    recipe isOdd[Bool res] (Int& value) {
        res = __exposed.isOdd(value);
        deliver;
    }

    recipe ipow[Int res] (Int& base, Int& exponent) {
        res = __exposed.ipow(base, exponent);
        deliver;
    }

    recipe isqrt[Int res] (Int& value) {
        res = __exposed.isqrt(value);
        deliver;
    }

    recipe digits[Vector<Int> res] (Int& value) {
        res = __exposed.digits(value);
        deliver;
    }

    recipe digitSum[Int res] (Int& value) {
        res = __exposed.digitSum(value);
        deliver;
    }

    recipe digitCount[Int res] (Int& value) {
        res = __exposed.digitCount(value);
        deliver;
    }

    recipe popcount[Int res] (Int& value) {
        res = __exposed.popcount(value);
        deliver;
    }

    recipe bitLength[Int res] (Int& value) {
        res = __exposed.bitLength(value);
        deliver;
    }

    recipe compare[Int res] (Int& a, Int& b) {
        res = __exposed.compare(a, b);
        deliver;
    }
}
