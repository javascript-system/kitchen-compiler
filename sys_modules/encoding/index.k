main module encoding {
    recipe base64Encode[String res] (String& text) {
        res = __exposed.base64Encode(text);
        deliver;
    }

    recipe base64Decode[String res] (String& text) {
        res = __exposed.base64Decode(text);
        deliver;
    }

    recipe hexEncode[String res] (String& text) {
        res = __exposed.hexEncode(text);
        deliver;
    }

    recipe hexDecode[String res] (String& text) {
        res = __exposed.hexDecode(text);
        deliver;
    }

    recipe urlEncode[String res] (String& text) {
        res = __exposed.urlEncode(text);
        deliver;
    }

    recipe urlDecode[String res] (String& text) {
        res = __exposed.urlDecode(text);
        deliver;
    }
}
