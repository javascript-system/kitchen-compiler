main module regex {
    recipe matches[Bool res] (String& text, String& pattern) {
        res = __exposed.matches(text, pattern);
        deliver;
    }

    recipe search[Bool res] (String& text, String& pattern) {
        res = __exposed.search(text, pattern);
        deliver;
    }

    recipe find[String res] (String& text, String& pattern) {
        res = __exposed.find(text, pattern);
        deliver;
    }

    recipe indexOfMatch[Int res] (String& text, String& pattern) {
        res = __exposed.indexOfMatch(text, pattern);
        deliver;
    }

    recipe findAll[Vector<String> res] (String& text, String& pattern) {
        res = __exposed.findAll(text, pattern);
        deliver;
    }

    recipe count[Int res] (String& text, String& pattern) {
        res = __exposed.count(text, pattern);
        deliver;
    }

    recipe groups[Vector<String> res] (String& text, String& pattern) {
        res = __exposed.groups(text, pattern);
        deliver;
    }

    recipe replace[String res] (String& text, String& pattern, String& replacement) {
        res = __exposed.replace(text, pattern, replacement);
        deliver;
    }

    recipe replaceFirst[String res] (String& text, String& pattern, String& replacement) {
        res = __exposed.replaceFirst(text, pattern, replacement);
        deliver;
    }

    recipe split[Vector<String> res] (String& text, String& pattern) {
        res = __exposed.split(text, pattern);
        deliver;
    }
}
