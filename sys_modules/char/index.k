main module char {
    recipe isDigit[Bool res] (Char& value) {
        res = __exposed.isDigit(value);
        deliver;
    }

    recipe isAlpha[Bool res] (Char& value) {
        res = __exposed.isAlpha(value);
        deliver;
    }

    recipe isAlnum[Bool res] (Char& value) {
        res = __exposed.isAlnum(value);
        deliver;
    }

    recipe isUpper[Bool res] (Char& value) {
        res = __exposed.isUpper(value);
        deliver;
    }

    recipe isLower[Bool res] (Char& value) {
        res = __exposed.isLower(value);
        deliver;
    }

    recipe isSpace[Bool res] (Char& value) {
        res = __exposed.isSpace(value);
        deliver;
    }

    recipe isPunct[Bool res] (Char& value) {
        res = __exposed.isPunct(value);
        deliver;
    }

    recipe isHexDigit[Bool res] (Char& value) {
        res = __exposed.isHexDigit(value);
        deliver;
    }

    recipe toUpper[Char res] (Char& value) {
        res = __exposed.toUpper(value);
        deliver;
    }

    recipe toLower[Char res] (Char& value) {
        res = __exposed.toLower(value);
        deliver;
    }

    recipe toInt[Int res] (Char& value) {
        res = __exposed.toInt(value);
        deliver;
    }

    recipe fromInt[Char res] (Int& value) {
        res = __exposed.fromInt(value);
        deliver;
    }

    recipe toString[String res] (Char& value) {
        res = __exposed.toString(value);
        deliver;
    }

    recipe digitValue[Int res] (Char& value) {
        res = __exposed.digitValue(value);
        deliver;
    }

    recipe fromDigit[Char res] (Int& value) {
        res = __exposed.fromDigit(value);
        deliver;
    }
}
