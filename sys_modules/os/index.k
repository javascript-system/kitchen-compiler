main module os {
    // ---- Ambiente ----
    recipe env[String res] (String& name) {
        res = __exposed.env(name);
        deliver;
    }

    recipe envOr[String res] (String& name, String& fallback) {
        res = __exposed.envOr(name, fallback);
        deliver;
    }

    recipe hasEnv[Bool res] (String& name) {
        res = __exposed.hasEnv(name);
        deliver;
    }

    func setEnv(String& name, String& value) {
        __exposed.setEnv(name, value);
    }

    func unsetEnv(String& name) {
        __exposed.unsetEnv(name);
    }

    recipe envKeys[Vector<String>& res] {
        res = __exposed.envKeys();
        deliver;
    }

    // ---- Sistema e Hardware ----
    recipe platform[String res] {
        res = __exposed.platform();
        deliver;
    }

    recipe arch[String res] {
        res = __exposed.arch();
        deliver;
    }

    recipe endianness[String res] {
        res = __exposed.endianness();
        deliver;
    }

    recipe cpuCount[Int res] {
        res = __exposed.cpuCount();
        deliver;
    }

    recipe hostname[String res] {
        res = __exposed.hostname();
        deliver;
    }

    recipe username[String res] {
        res = __exposed.username();
        deliver;
    }

    recipe uptimeMs[Int res] {
        res = __exposed.uptimeMs();
        deliver;
    }

    // ---- Diretórios e Caminhos ----
    recipe cwd[String res] {
        res = __exposed.cwd();
        deliver;
    }

    func chdir(String& path) {
        __exposed.chdir(path);
    }

    recipe homeDir[String res] {
        res = __exposed.homeDir();
        deliver;
    }

    recipe tempDir[String res] {
        res = __exposed.tempDir();
        deliver;
    }

    recipe exePath[String res] {
        res = __exposed.exePath();
        deliver;
    }

    recipe pathSep[String res] {
        res = __exposed.pathSep();
        deliver;
    }

    recipe pathJoin[String res] (String& base, String& child) {
        res = __exposed.pathJoin(base, child);
        deliver;
    }

    recipe pathNormalize[String res] (String& path) {
        res = __exposed.pathNormalize(path);
        deliver;
    }

    // ---- Processos e Execução ----
    recipe pid[Int res] {
        res = __exposed.pid();
        deliver;
    }

    recipe ppid[Int res] {
        res = __exposed.ppid();
        deliver;
    }

    recipe which[String res] (String& binary) {
        res = __exposed.which(binary);
        deliver;
    }

    recipe run[Int res] (String& command) {
        res = __exposed.run(command);
        deliver;
    }

    recipe capture[String res] (String& command) {
        res = __exposed.capture(command);
        deliver;
    }

    func quit(Int code) {
        __exposed.quit(code);
    }
}
