main module string {
    recipe itoa[String res] (Int& value) {
        res = __exposed.itoa(value);
        deliver;
    }

    recipe ftoa[String res] (auto value) {
        res = __exposed.ftoa(value);
        deliver;
    }

    recipe parseInt[Int res] (String& text) {
        res = __exposed.parseInt(text);
        deliver;
    }

    recipe parseFloat[Float res] (String& text) {
        res = __exposed.parseFloat(text);
        deliver;
    }

    recipe isInt[Bool res] (String& text) {
        res = __exposed.isInt(text);
        deliver;
    }

    recipe isFloat[Bool res] (String& text) {
        res = __exposed.isFloat(text);
        deliver;
    }

    recipe toUpper[String res] (String& text) {
        res = __exposed.toUpper(text);
        deliver;
    }

    recipe toLower[String res] (String& text) {
        res = __exposed.toLower(text);
        deliver;
    }

    recipe capitalize[String res] (String& text) {
        res = __exposed.capitalize(text);
        deliver;
    }

    recipe length[Int res] (String& text) {
        res = __exposed.length(text);
        deliver;
    }

    recipe isEmpty[Bool res] (String& text) {
        res = __exposed.isEmpty(text);
        deliver;
    }

    recipe isBlank[Bool res] (String& text) {
        res = __exposed.isBlank(text);
        deliver;
    }

    recipe trim[String res] (String& text) {
        res = __exposed.trim(text);
        deliver;
    }

    recipe trimStart[String res] (String& text) {
        res = __exposed.trimStart(text);
        deliver;
    }

    recipe trimEnd[String res] (String& text) {
        res = __exposed.trimEnd(text);
        deliver;
    }

    recipe contains[Bool res] (String& text, String& part) {
        res = __exposed.contains(text, part);
        deliver;
    }

    recipe startsWith[Bool res] (String& text, String& part) {
        res = __exposed.startsWith(text, part);
        deliver;
    }

    recipe endsWith[Bool res] (String& text, String& part) {
        res = __exposed.endsWith(text, part);
        deliver;
    }

    recipe indexOf[Int res] (String& text, String& part) {
        res = __exposed.indexOf(text, part);
        deliver;
    }

    recipe lastIndexOf[Int res] (String& text, String& part) {
        res = __exposed.lastIndexOf(text, part);
        deliver;
    }

    recipe count[Int res] (String& text, String& part) {
        res = __exposed.count(text, part);
        deliver;
    }

    recipe replace[String res] (String& text, String& from, String& to) {
        res = __exposed.replace(text, from, to);
        deliver;
    }

    recipe replaceFirst[String res] (String& text, String& from, String& to) {
        res = __exposed.replaceFirst(text, from, to);
        deliver;
    }

    recipe removePrefix[String res] (String& text, String& part) {
        res = __exposed.removePrefix(text, part);
        deliver;
    }

    recipe removeSuffix[String res] (String& text, String& part) {
        res = __exposed.removeSuffix(text, part);
        deliver;
    }

    recipe substr[String res] (String& text, Int& start, Int& amount = -1) {
        res = __exposed.substr(text, start, amount);
        deliver;
    }

    recipe left[String res] (String& text, Int& amount) {
        res = __exposed.left(text, amount);
        deliver;
    }

    recipe right[String res] (String& text, Int& amount) {
        res = __exposed.right(text, amount);
        deliver;
    }

    recipe charAt[Char res] (String& text, Int& index) {
        res = __exposed.charAt(text, index);
        deliver;
    }

    recipe times[String res] (String& text, Int& amount) {
        res = __exposed.times(text, amount);
        deliver;
    }

    recipe padLeft[String res] (String& text, Int& width, String& filler = " ") {
        res = __exposed.padLeft(text, width, filler);
        deliver;
    }

    recipe padRight[String res] (String& text, Int& width, String& filler = " ") {
        res = __exposed.padRight(text, width, filler);
        deliver;
    }

    recipe center[String res] (String& text, Int& width, String& filler = " ") {
        res = __exposed.center(text, width, filler);
        deliver;
    }

    recipe truncate[String res] (String& text, Int& width, String& marker = "...") {
        res = __exposed.truncate(text, width, marker);
        deliver;
    }

    recipe split[Vector<String> res] (String& text, String& separator) {
        res = __exposed.split(text, separator);
        deliver;
    }

    recipe words[Vector<String> res] (String& text) {
        res = __exposed.words(text);
        deliver;
    }

    recipe splitLines[Vector<String> res] (String& text) {
        res = __exposed.splitLines(text);
        deliver;
    }

    recipe chars[Vector<Char> res] (String& text) {
        res = __exposed.chars(text);
        deliver;
    }

    recipe fromChars[String res] (Vector<auto>& items) {
        res = __exposed.fromChars(items);
        deliver;
    }

    recipe reverse[String res] (String& text) {
        res = __exposed.reverse(text);
        deliver;
    }

    recipe isPalindrome[Bool res] (String& text) {
        res = __exposed.isPalindrome(text);
        deliver;
    }

    recipe equalsIgnoreCase[Bool res] (String& a, String& b) {
        res = __exposed.equalsIgnoreCase(a, b);
        deliver;
    }

    recipe compare[Int res] (String& a, String& b) {
        res = __exposed.compare(a, b);
        deliver;
    }
}
