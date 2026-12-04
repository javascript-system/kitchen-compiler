main module os {
    recipe env[String res] (String& name) {
        res = __exposed.env(name);
        deliver;
    }

    recipe hasEnv[Bool res] (String& name) {
        res = __exposed.hasEnv(name);
        deliver;
    }

    func setEnv(String& name, String& value) {
        __exposed.setEnv(name, value);
    }

    recipe platform[String res] {
        res = __exposed.platform();
        deliver;
    }

    recipe cpuCount[Int res] {
        res = __exposed.cpuCount();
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
}
