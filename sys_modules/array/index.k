main module array {
    recipe length[Int res] (Vector<auto>& items) {
        res = __exposed.length(items);
        deliver;
    }

    recipe isEmpty[Bool res] (Vector<auto>& items) {
        res = __exposed.isEmpty(items);
        deliver;
    }

    recipe first[auto res] (Vector<auto>& items) {
        res = __exposed.first(items);
        deliver;
    }

    recipe last[auto res] (Vector<auto>& items) {
        res = __exposed.last(items);
        deliver;
    }

    recipe sum[auto res] (Vector<auto>& items) {
        res = __exposed.sum(items);
        deliver;
    }

    recipe min[auto res] (Vector<auto>& items) {
        res = __exposed.min(items);
        deliver;
    }

    recipe max[auto res] (Vector<auto>& items) {
        res = __exposed.max(items);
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

    func fill(Vector<auto>& items, auto value) {
        __exposed.fill(items, value);
    }

    func rotate(Vector<auto>& items, Int& amount) {
        __exposed.rotate(items, amount);
    }

    recipe toVector[Vector<auto> res] (Vector<auto>& items) {
        res = __exposed.toVector(items);
        deliver;
    }

    recipe reversed[Vector<auto> res] (Vector<auto>& items) {
        res = __exposed.reversed(items);
        deliver;
    }

    recipe sorted[Vector<auto> res] (Vector<auto>& items) {
        res = __exposed.sorted(items);
        deliver;
    }

    recipe slice[Vector<auto> res] (Vector<auto>& items, Int& from, Int& to) {
        res = __exposed.slice(items, from, to);
        deliver;
    }

    recipe equals[Bool res] (Vector<auto>& a, Vector<auto>& b) {
        res = __exposed.equals(a, b);
        deliver;
    }

    recipe join[String res] (Vector<auto>& items, String& separator = ", ") {
        res = __exposed.join(items, separator);
        deliver;
    }
}
