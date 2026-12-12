main module buffer {
    recipe lastError[String res] {
        res = __exposed.lastError();
        deliver;
    }

    func clearError {
        __exposed.clearError();
    }

    recipe isValid[Bool res] {
        res = __exposed.isValid();
        deliver;
    }

    recipe readFile[String res] (String& path) {
        res = __exposed.readFile(path);
        deliver;
    }

    recipe writeFile[Bool res] (String& path, String& data) {
        res = __exposed.writeFile(path, data);
        deliver;
    }

    recipe appendFile[Bool res] (String& path, String& data) {
        res = __exposed.appendFile(path, data);
        deliver;
    }

    recipe readRange[String res] (String& path, Int& offset, Int& length) {
        res = __exposed.readRange(path, offset, length);
        deliver;
    }

    recipe writeAt[Bool res] (String& path, Int& offset, String& data) {
        res = __exposed.writeAt(path, offset, data);
        deliver;
    }

    recipe truncateFile[Bool res] (String& path, Int& size) {
        res = __exposed.truncateFile(path, size);
        deliver;
    }

    recipe fileSize[Int res] (String& path) {
        res = __exposed.fileSize(path);
        deliver;
    }

    recipe open[Int res] (String& path, String& mode = "r") {
        res = __exposed.open(path, mode);
        deliver;
    }

    recipe close[Bool res] (Int& file) {
        res = __exposed.close(file);
        deliver;
    }

    recipe isOpen[Bool res] (Int& file) {
        res = __exposed.isOpen(file);
        deliver;
    }

    recipe read[String res] (Int& file, Int& count) {
        res = __exposed.read(file, count);
        deliver;
    }

    recipe readLine[String res] (Int& file) {
        res = __exposed.readLine(file);
        deliver;
    }

    recipe write[Int res] (Int& file, String& data) {
        res = __exposed.write(file, data);
        deliver;
    }

    recipe seek[Bool res] (Int& file, Int& offset, Int& whence = 0) {
        res = __exposed.seek(file, offset, whence);
        deliver;
    }

    recipe tell[Int res] (Int& file) {
        res = __exposed.tell(file);
        deliver;
    }

    recipe flush[Bool res] (Int& file) {
        res = __exposed.flush(file);
        deliver;
    }

    recipe atEnd[Bool res] (Int& file) {
        res = __exposed.atEnd(file);
        deliver;
    }

    recipe sizeOf[Int res] (Int& file) {
        res = __exposed.sizeOf(file);
        deliver;
    }

    recipe truncate[Bool res] (Int& file, Int& size) {
        res = __exposed.truncate(file, size);
        deliver;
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

    recipe remove[Bool res] (String& path) {
        res = __exposed.remove(path);
        deliver;
    }

    recipe removeAll[Int res] (String& path) {
        res = __exposed.removeAll(path);
        deliver;
    }

    recipe rename[Bool res] (String& source, String& target) {
        res = __exposed.rename(source, target);
        deliver;
    }

    recipe copy[Bool res] (String& source, String& target, Bool& overwrite = false) {
        res = __exposed.copy(source, target, overwrite);
        deliver;
    }

    recipe makeDir[Bool res] (String& path) {
        res = __exposed.makeDir(path);
        deliver;
    }

    recipe listDir[Vector<String> res] (String& path) {
        res = __exposed.listDir(path);
        deliver;
    }

    recipe walkDir[Vector<String> res] (String& path) {
        res = __exposed.walkDir(path);
        deliver;
    }

    recipe tempPath[String res] (String& prefix = "kc_") {
        res = __exposed.tempPath(prefix);
        deliver;
    }

    recipe makeTempFile[String res] (String& prefix = "kc_") {
        res = __exposed.makeTempFile(prefix);
        deliver;
    }

    recipe makeTempDir[String res] (String& prefix = "kc_") {
        res = __exposed.makeTempDir(prefix);
        deliver;
    }

    recipe absolutePath[String res] (String& path) {
        res = __exposed.absolutePath(path);
        deliver;
    }

    recipe normalizePath[String res] (String& path) {
        res = __exposed.normalizePath(path);
        deliver;
    }

    recipe modifiedTime[Int res] (String& path) {
        res = __exposed.modifiedTime(path);
        deliver;
    }

    recipe permissions[Int res] (String& path) {
        res = __exposed.permissions(path);
        deliver;
    }

    recipe setPermissions[Bool res] (String& path, Int& mode) {
        res = __exposed.setPermissions(path, mode);
        deliver;
    }

    recipe joinPath[String res] (Vector<String>& parts) {
        res = __exposed.joinPath(parts);
        deliver;
    }

    recipe fileName[String res] (String& path) {
        res = __exposed.fileName(path);
        deliver;
    }

    recipe fileStem[String res] (String& path) {
        res = __exposed.fileStem(path);
        deliver;
    }

    recipe extension[String res] (String& path) {
        res = __exposed.extension(path);
        deliver;
    }

    recipe parentPath[String res] (String& path) {
        res = __exposed.parentPath(path);
        deliver;
    }

    recipe fromBytes[String res] (Vector<Int>& values) {
        res = __exposed.fromBytes(values);
        deliver;
    }

    recipe toBytes[Vector<Int> res] (String& data) {
        res = __exposed.toBytes(data);
        deliver;
    }

    recipe zeros[String res] (Int& count) {
        res = __exposed.zeros(count);
        deliver;
    }

    recipe repeatByte[String res] (Int& value, Int& count) {
        res = __exposed.repeatByte(value, count);
        deliver;
    }

    recipe byteLength[Int res] (String& data) {
        res = __exposed.byteLength(data);
        deliver;
    }

    recipe byteAt[Int res] (String& data, Int& index) {
        res = __exposed.byteAt(data, index);
        deliver;
    }

    func setByte(String& data, Int& index, Int& value) {
        __exposed.setByte(data, index, value);
    }

    recipe slice[String res] (String& data, Int& start, Int& length) {
        res = __exposed.slice(data, start, length);
        deliver;
    }

    recipe find[Int res] (String& data, String& needle, Int& from = 0) {
        res = __exposed.find(data, needle, from);
        deliver;
    }

    recipe compare[Int res] (String& a, String& b) {
        res = __exposed.compare(a, b);
        deliver;
    }

    recipe reverseBytes[String res] (String& data) {
        res = __exposed.reverseBytes(data);
        deliver;
    }

    recipe xorBytes[String res] (String& data, String& key) {
        res = __exposed.xorBytes(data, key);
        deliver;
    }

    func insertBytes(String& data, Int& offset, String& bytes) {
        __exposed.insertBytes(data, offset, bytes);
    }

    func eraseBytes(String& data, Int& offset, Int& count) {
        __exposed.eraseBytes(data, offset, count);
    }

    func overwrite(String& data, Int& offset, String& bytes) {
        __exposed.overwrite(data, offset, bytes);
    }

    func resize(String& data, Int& size, Int& fill = 0) {
        __exposed.resize(data, size, fill);
    }

    recipe readUInt[Int res] (String& data, Int& offset, Int& size, Bool& bigEndian = false) {
        res = __exposed.readUInt(data, offset, size, bigEndian);
        deliver;
    }

    recipe readInt[Int res] (String& data, Int& offset, Int& size, Bool& bigEndian = false) {
        res = __exposed.readInt(data, offset, size, bigEndian);
        deliver;
    }

    func writeUInt(String& data, Int& offset, Int& size, Int& value, Bool& bigEndian = false) {
        __exposed.writeUInt(data, offset, size, value, bigEndian);
    }

    recipe packUInt[String res] (Int& value, Int& size, Bool& bigEndian = false) {
        res = __exposed.packUInt(value, size, bigEndian);
        deliver;
    }

    recipe readFloat[Float res] (String& data, Int& offset, Int& size = 8, Bool& bigEndian = false) {
        res = __exposed.readFloat(data, offset, size, bigEndian);
        deliver;
    }

    func writeFloat(String& data, Int& offset, Int& size, Float& value, Bool& bigEndian = false) {
        __exposed.writeFloat(data, offset, size, value, bigEndian);
    }

    recipe packFloat[String res] (Float& value, Int& size = 8, Bool& bigEndian = false) {
        res = __exposed.packFloat(value, size, bigEndian);
        deliver;
    }

    recipe toHex[String res] (String& data, Bool& upper = false) {
        res = __exposed.toHex(data, upper);
        deliver;
    }

    recipe fromHex[String res] (String& text) {
        res = __exposed.fromHex(text);
        deliver;
    }

    recipe toBase64[String res] (String& data, Bool& urlSafe = false) {
        res = __exposed.toBase64(data, urlSafe);
        deliver;
    }

    recipe fromBase64[String res] (String& text) {
        res = __exposed.fromBase64(text);
        deliver;
    }

    recipe crc32[Int res] (String& data) {
        res = __exposed.crc32(data);
        deliver;
    }

    recipe hexDump[String res] (String& data, Int& width = 16) {
        res = __exposed.hexDump(data, width);
        deliver;
    }

    recipe isUtf8[Bool res] (String& data) {
        res = __exposed.isUtf8(data);
        deliver;
    }
}
