main module object {
    recipe keys[Vector<String> res] (Object& value) {
        res = __exposed.keys(value);
        deliver;
    }

    recipe length[Int res] (Object& value) {
        res = __exposed.length(value);
        deliver;
    }

    recipe isEmpty[Bool res] (Object& value) {
        res = __exposed.isEmpty(value);
        deliver;
    }

    recipe hasKey[Bool res] (Object& value, String& key) {
        res = __exposed.hasKey(value, key);
        deliver;
    }

    recipe keyList[String res] (Object& value, String& separator = ", ") {
        res = __exposed.keyList(value, separator);
        deliver;
    }
}
