main module cli {
    func print(String& msg) {
        __exposed.print(msg);
    }

    func println(String& msg) {
        __exposed.println(msg);
    }

    func eprint(String& msg) {
        __exposed.eprint(msg);
    }

    func eprintln(String& msg) {
        __exposed.eprintln(msg);
    }

    recipe input[String res] (String& prompt) {
        res = __exposed.input(prompt);
        deliver;
    }

    recipe readLine[String res] {
        res = __exposed.readLine();
        deliver;
    }

    recipe readAll[String res] {
        res = __exposed.readAll();
        deliver;
    }

    recipe hasInput[Bool res] {
        res = __exposed.hasInput();
        deliver;
    }

    recipe inputInt[Int res] (String& prompt) {
        res = __exposed.inputInt(prompt);
        deliver;
    }

    recipe inputFloat[Float res] (String& prompt) {
        res = __exposed.inputFloat(prompt);
        deliver;
    }

    recipe confirm[Bool res] (String& prompt) {
        res = __exposed.confirm(prompt);
        deliver;
    }

    recipe choose[Int res] (String& prompt, Vector<auto>& options) {
        res = __exposed.choose(prompt, options);
        deliver;
    }

    func clear {
        __exposed.clear();
    }

    func beep {
        __exposed.beep();
    }

    recipe bold[String res] (String& text) {
        res = __exposed.bold(text);
        deliver;
    }

    recipe dim[String res] (String& text) {
        res = __exposed.dim(text);
        deliver;
    }

    recipe underline[String res] (String& text) {
        res = __exposed.underline(text);
        deliver;
    }

    recipe red[String res] (String& text) {
        res = __exposed.red(text);
        deliver;
    }

    recipe green[String res] (String& text) {
        res = __exposed.green(text);
        deliver;
    }

    recipe yellow[String res] (String& text) {
        res = __exposed.yellow(text);
        deliver;
    }

    recipe blue[String res] (String& text) {
        res = __exposed.blue(text);
        deliver;
    }

    recipe magenta[String res] (String& text) {
        res = __exposed.magenta(text);
        deliver;
    }

    recipe cyan[String res] (String& text) {
        res = __exposed.cyan(text);
        deliver;
    }

    recipe gray[String res] (String& text) {
        res = __exposed.gray(text);
        deliver;
    }

    recipe progress[String res] (Int& current, Int& total, Int& width = 20) {
        res = __exposed.progress(current, total, width);
        deliver;
    }

    recipe argv[Vector<String> res] {
        res = __exposed.argv();
        deliver;
    }

    recipe args[Vector<String> res] {
        res = __exposed.args();
        deliver;
    }
}
