main module float {
    recipe toString[String res] (auto value) {
        res = __exposed.toString(value);
        deliver;
    }

    recipe toFixed[String res] (auto value, Int& decimals = 2) {
        res = __exposed.toFixed(value, decimals);
        deliver;
    }

    recipe roundTo[Float res] (auto value, Int& decimals = 0) {
        res = __exposed.roundTo(value, decimals);
        deliver;
    }

    recipe truncate[Float res] (auto value) {
        res = __exposed.truncate(value);
        deliver;
    }

    recipe fraction[Float res] (auto value) {
        res = __exposed.fraction(value);
        deliver;
    }

    recipe isNaN[Bool res] (auto value) {
        res = __exposed.isNaN(value);
        deliver;
    }

    recipe isInfinite[Bool res] (auto value) {
        res = __exposed.isInfinite(value);
        deliver;
    }

    recipe isFinite[Bool res] (auto value) {
        res = __exposed.isFinite(value);
        deliver;
    }

    recipe approxEqual[Bool res] (auto a, auto b, Float& tolerance = 0.000000001) {
        res = __exposed.approxEqual(a, b, tolerance);
        deliver;
    }

    recipe toInt[Int res] (auto value) {
        res = __exposed.toInt(value);
        deliver;
    }

    recipe compare[Int res] (auto a, auto b) {
        res = __exposed.compare(a, b);
        deliver;
    }
}
