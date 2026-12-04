main module vector {
    func push(Vector<auto>& items, auto item) {
        __exposed.push(items, item);
    }

    recipe pop[auto res] (Vector<auto>& items) {
        res = __exposed.pop(items);
        deliver;
    }

    recipe length[Int res] (Vector<auto>& items) {
        res = __exposed.length(items);
        deliver;
    }

    recipe isEmpty[Bool res] (Vector<auto>& items) {
        res = __exposed.isEmpty(items);
        deliver;
    }

    func clear(Vector<auto>& items) {
        __exposed.clear(items);
    }

    func insert(Vector<auto>& items, Int& index, auto item) {
        __exposed.insert(items, index, item);
    }

    func remove(Vector<auto>& items, Int& index) {
        __exposed.remove(items, index);
    }

    recipe removeValue[Bool res] (Vector<auto>& items, auto item) {
        res = __exposed.removeValue(items, item);
        deliver;
    }

    func unique(Vector<auto>& items) {
        __exposed.unique(items);
    }

    func extend(Vector<auto>& items, Vector<auto>& other) {
        __exposed.extend(items, other);
    }

    func truncate(Vector<auto>& items, Int& size) {
        __exposed.truncate(items, size);
    }

    recipe first[auto res] (Vector<auto>& items) {
        res = __exposed.first(items);
        deliver;
    }

    recipe last[auto res] (Vector<auto>& items) {
        res = __exposed.last(items);
        deliver;
    }

    recipe max[auto res] (Vector<auto>& items) {
        res = __exposed.max(items);
        deliver;
    }

    recipe min[auto res] (Vector<auto>& items) {
        res = __exposed.min(items);
        deliver;
    }

    recipe sum[auto res] (Vector<auto>& items) {
        res = __exposed.sum(items);
        deliver;
    }

    recipe contains[Bool res] (Vector<auto>& items, auto item) {
        res = __exposed.contains(items, item);
        deliver;
    }

    recipe indexOf[Int res] (Vector<auto>& items, auto item) {
        res = __exposed.indexOf(items, item);
        deliver;
    }

    recipe count[Int res] (Vector<auto>& items, auto item) {
        res = __exposed.count(items, item);
        deliver;
    }

    func reverse(Vector<auto>& items) {
        __exposed.reverse(items);
    }

    func sort(Vector<auto>& items) {
        __exposed.sort(items);
    }

    func sortDesc(Vector<auto>& items) {
        __exposed.sortDesc(items);
    }

    func sortBy(Vector<auto>& items, Function key) {
        __exposed.sortBy(items, key);
    }

    recipe isSorted[Bool res] (Vector<auto>& items) {
        res = __exposed.isSorted(items);
        deliver;
    }

    recipe binarySearch[Int res] (Vector<auto>& items, auto item) {
        res = __exposed.binarySearch(items, item);
        deliver;
    }

    func swap(Vector<auto>& items, Int& a, Int& b) {
        __exposed.swap(items, a, b);
    }

    recipe slice[Vector<auto> res] (Vector<auto>& items, Int& from, Int& to) {
        res = __exposed.slice(items, from, to);
        deliver;
    }

    recipe head[Vector<auto> res] (Vector<auto>& items, Int& amount) {
        res = __exposed.head(items, amount);
        deliver;
    }

    recipe tail[Vector<auto> res] (Vector<auto>& items, Int& amount) {
        res = __exposed.tail(items, amount);
        deliver;
    }

    recipe copy[Vector<auto> res] (Vector<auto>& items) {
        res = __exposed.copy(items);
        deliver;
    }

    recipe concat[Vector<auto> res] (Vector<auto>& a, Vector<auto>& b) {
        res = __exposed.concat(a, b);
        deliver;
    }

    recipe join[String res] (Vector<auto>& items, String& separator = ", ") {
        res = __exposed.join(items, separator);
        deliver;
    }

    func each(Vector<auto>& items, Function action) {
        __exposed.each(items, action);
    }

    recipe filter[Vector<auto> res] (Vector<auto>& items, Function<Bool> predicate) {
        res = __exposed.filter(items, predicate);
        deliver;
    }

    recipe any[Bool res] (Vector<auto>& items, Function<Bool> predicate) {
        res = __exposed.any(items, predicate);
        deliver;
    }

    recipe all[Bool res] (Vector<auto>& items, Function<Bool> predicate) {
        res = __exposed.all(items, predicate);
        deliver;
    }

    recipe countIf[Int res] (Vector<auto>& items, Function<Bool> predicate) {
        res = __exposed.countIf(items, predicate);
        deliver;
    }

    recipe findIndex[Int res] (Vector<auto>& items, Function<Bool> predicate) {
        res = __exposed.findIndex(items, predicate);
        deliver;
    }

    recipe reduce[auto res] (Vector<auto>& items, auto initial, Function combine) {
        res = __exposed.reduce(items, initial, combine);
        deliver;
    }

    recipe fill[Vector<auto> res] (Union<[Int, Float, String, Char, Vector<auto>]> value, Int& amount) {
        res = __exposed.fill(value, amount);
        deliver;
    }

    recipe range[Vector<Int> res] (Int& amount) {
        res = __exposed.range(amount);
        deliver;
    }

    recipe rangeBetween[Vector<Int> res] (Int& from, Int& to, Int& step = 1) {
        res = __exposed.rangeBetween(from, to, step);
        deliver;
    }
}
