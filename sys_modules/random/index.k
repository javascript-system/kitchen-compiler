main module random {
    func seed(Int& value) {
        __exposed.seed(value);
    }

    recipe between[Int res] (Int& low, Int& high) {
        res = __exposed.between(low, high);
        deliver;
    }

    recipe unit[Float res] {
        res = __exposed.unit();
        deliver;
    }

    recipe decimal[Float res] (auto low, auto high) {
        res = __exposed.decimal(low, high);
        deliver;
    }

    recipe gaussian[Float res] (auto mean, auto deviation) {
        res = __exposed.gaussian(mean, deviation);
        deliver;
    }

    recipe chance[Bool res] (auto probability) {
        res = __exposed.chance(probability);
        deliver;
    }

    recipe coin[Bool res] {
        res = __exposed.coin();
        deliver;
    }

    recipe pick[auto res] (Vector<auto>& items) {
        res = __exposed.pick(items);
        deliver;
    }

    recipe pickWeighted[auto res] (Vector<auto>& items, Vector<auto>& weights) {
        res = __exposed.pickWeighted(items, weights);
        deliver;
    }

    func shuffle(Vector<auto>& items) {
        __exposed.shuffle(items);
    }

    recipe sample[Vector<auto> res] (Vector<auto>& items, Int& amount) {
        res = __exposed.sample(items, amount);
        deliver;
    }

    recipe text[String res] (Int& length) {
        res = __exposed.text(length);
        deliver;
    }

    recipe hex[String res] (Int& length) {
        res = __exposed.hex(length);
        deliver;
    }

    recipe uuid[String res] {
        res = __exposed.uuid();
        deliver;
    }
}
