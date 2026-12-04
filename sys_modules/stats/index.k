main module stats {
    recipe mean[Float res] (Vector<auto>& items) {
        res = __exposed.mean(items);
        deliver;
    }

    recipe median[Float res] (Vector<auto>& items) {
        res = __exposed.median(items);
        deliver;
    }

    recipe variance[Float res] (Vector<auto>& items) {
        res = __exposed.variance(items);
        deliver;
    }

    recipe stddev[Float res] (Vector<auto>& items) {
        res = __exposed.stddev(items);
        deliver;
    }

    recipe mode[auto res] (Vector<auto>& items) {
        res = __exposed.mode(items);
        deliver;
    }

    recipe product[Float res] (Vector<auto>& items) {
        res = __exposed.product(items);
        deliver;
    }

    recipe percentile[Float res] (Vector<auto>& items, auto percent) {
        res = __exposed.percentile(items, percent);
        deliver;
    }

    recipe range[Float res] (Vector<auto>& items) {
        res = __exposed.range(items);
        deliver;
    }
}
