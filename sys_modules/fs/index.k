main module fs {
    recipe realPath[String res] (String& path) {
        res = __exposed.realPath(path);
        deliver;
    }

    recipe isInside[Bool res] (String& base, String& path) {
        res = __exposed.isInside(base, path);
        deliver;
    }

    recipe canRead[Bool res] (String& path) {
        res = __exposed.canRead(path);
        deliver;
    }

    recipe read[String res] (String& path) {
        res = __exposed.read(path);
        deliver;
    }

    recipe readOr[String res] (String& path, String& fallback) {
        res = __exposed.readOr(path, fallback);
        deliver;
    }

    func write(String& path, String& content) {
        __exposed.write(path, content);
    }

    func append(String& path, String& content) {
        __exposed.append(path, content);
    }

    recipe lines[Vector<String> res] (String& path) {
        res = __exposed.lines(path);
        deliver;
    }

    func writeLines(String& path, Vector<auto>& items) {
        __exposed.writeLines(path, items);
    }

    recipe exists[Bool res] (String& path) {
        res = __exposed.exists(path);
        deliver;
    }

    recipe isFile[Bool res] (String& path) {
        res = __exposed.isFile(path);
        deliver;
    }

    recipe isDir[Bool res] (String& path) {
        res = __exposed.isDir(path);
        deliver;
    }

    func remove(String& path) {
        __exposed.remove(path);
    }

    recipe removeAll[Int res] (String& path) {
        res = __exposed.removeAll(path);
        deliver;
    }

    func makeDir(String& path) {
        __exposed.makeDir(path);
    }

    recipe list[Vector<String> res] (String& path) {
        res = __exposed.list(path);
        deliver;
    }

    recipe size[Int res] (String& path) {
        res = __exposed.size(path);
        deliver;
    }

    func copy(String& from, String& to) {
        __exposed.copy(from, to);
    }

    func move(String& from, String& to) {
        __exposed.move(from, to);
    }

    recipe name[String res] (String& path) {
        res = __exposed.name(path);
        deliver;
    }

    recipe stem[String res] (String& path) {
        res = __exposed.stem(path);
        deliver;
    }

    recipe extension[String res] (String& path) {
        res = __exposed.extension(path);
        deliver;
    }

    recipe parent[String res] (String& path) {
        res = __exposed.parent(path);
        deliver;
    }

    recipe join[String res] (String& base, String& part) {
        res = __exposed.join(base, part);
        deliver;
    }

    recipe absolute[String res] (String& path) {
        res = __exposed.absolute(path);
        deliver;
    }

    recipe cwd[String res] {
        res = __exposed.cwd();
        deliver;
    }

    recipe tempDir[String res] {
        res = __exposed.tempDir();
        deliver;
    }
}
