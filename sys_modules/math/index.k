main module math {
    public {
        Float PI: 3.141592653589793,
        Float E: 2.718281828459045,
        Float TAU: 6.283185307179586,
        Float SQRT2: 1.4142135623730951,
        Float LN2: 0.6931471805599453,
        Float PHI: 1.618033988749895
    }

    recipe abs[auto res] (auto value) {
        res = __exposed.abs(value);
        deliver;
    }

    recipe min[auto res] (auto a, auto b) {
        res = __exposed.min(a, b);
        deliver;
    }

    recipe max[auto res] (auto a, auto b) {
        res = __exposed.max(a, b);
        deliver;
    }

    recipe clamp[auto res] (auto value, auto low, auto high) {
        res = __exposed.clamp(value, low, high);
        deliver;
    }

    recipe mod[auto res] (auto a, auto b) {
        res = __exposed.mod(a, b);
        deliver;
    }

    recipe sqrt[Float res] (auto value) {
        res = __exposed.sqrt(value);
        deliver;
    }

    recipe cbrt[Float res] (auto value) {
        res = __exposed.cbrt(value);
        deliver;
    }

    recipe pow[Float res] (auto base, auto exponent) {
        res = __exposed.pow(base, exponent);
        deliver;
    }

    recipe hypot[Float res] (auto a, auto b) {
        res = __exposed.hypot(a, b);
        deliver;
    }

    recipe floor[Float res] (auto value) {
        res = __exposed.floor(value);
        deliver;
    }

    recipe ceil[Float res] (auto value) {
        res = __exposed.ceil(value);
        deliver;
    }

    recipe round[Float res] (auto value) {
        res = __exposed.round(value);
        deliver;
    }

    recipe trunc[Float res] (auto value) {
        res = __exposed.trunc(value);
        deliver;
    }

    recipe sin[Float res] (auto value) {
        res = __exposed.sin(value);
        deliver;
    }

    recipe cos[Float res] (auto value) {
        res = __exposed.cos(value);
        deliver;
    }

    recipe tan[Float res] (auto value) {
        res = __exposed.tan(value);
        deliver;
    }

    recipe asin[Float res] (auto value) {
        res = __exposed.asin(value);
        deliver;
    }

    recipe acos[Float res] (auto value) {
        res = __exposed.acos(value);
        deliver;
    }

    recipe atan[Float res] (auto value) {
        res = __exposed.atan(value);
        deliver;
    }

    recipe atan2[Float res] (auto y, auto x) {
        res = __exposed.atan2(y, x);
        deliver;
    }

    recipe sinh[Float res] (auto value) {
        res = __exposed.sinh(value);
        deliver;
    }

    recipe cosh[Float res] (auto value) {
        res = __exposed.cosh(value);
        deliver;
    }

    recipe tanh[Float res] (auto value) {
        res = __exposed.tanh(value);
        deliver;
    }

    recipe log[Float res] (auto value) {
        res = __exposed.log(value);
        deliver;
    }

    recipe log2[Float res] (auto value) {
        res = __exposed.log2(value);
        deliver;
    }

    recipe log10[Float res] (auto value) {
        res = __exposed.log10(value);
        deliver;
    }

    recipe logBase[Float res] (auto value, auto base) {
        res = __exposed.logBase(value, base);
        deliver;
    }

    recipe exp[Float res] (auto value) {
        res = __exposed.exp(value);
        deliver;
    }

    recipe toRadians[Float res] (auto degrees) {
        res = __exposed.toRadians(degrees);
        deliver;
    }

    recipe toDegrees[Float res] (auto radians) {
        res = __exposed.toDegrees(radians);
        deliver;
    }

    recipe lerp[Float res] (auto a, auto b, auto t) {
        res = __exposed.lerp(a, b, t);
        deliver;
    }

    recipe remap[Float res] (auto value, auto fromLow, auto fromHigh, auto toLow, auto toHigh) {
        res = __exposed.remap(value, fromLow, fromHigh, toLow, toHigh);
        deliver;
    }

    recipe sign[Int res] (auto value) {
        res = __exposed.sign(value);
        deliver;
    }

    recipe gcd[Int res] (Int& a, Int& b) {
        res = __exposed.gcd(a, b);
        deliver;
    }

    recipe lcm[Int res] (Int& a, Int& b) {
        res = __exposed.lcm(a, b);
        deliver;
    }

    recipe factorial[Int res] (Int& n) {
        res = __exposed.factorial(n);
        deliver;
    }

    recipe fibonacci[Int res] (Int& n) {
        res = __exposed.fibonacci(n);
        deliver;
    }

    recipe isPrime[Bool res] (Int& n) {
        res = __exposed.isPrime(n);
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
}
