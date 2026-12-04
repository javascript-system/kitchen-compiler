main module hash {
    recipe fnv1a[Int res] (String& text) {
        res = __exposed.fnv1a(text);
        deliver;
    }

    recipe djb2[Int res] (String& text) {
        res = __exposed.djb2(text);
        deliver;
    }

    recipe crc32[Int res] (String& text) {
        res = __exposed.crc32(text);
        deliver;
    }

    recipe sha256[String res] (String& text) {
        res = __exposed.sha256(text);
        deliver;
    }
}
