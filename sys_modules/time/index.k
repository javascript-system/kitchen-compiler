main module time {
    recipe now[Int res] {
        res = __exposed.now();
        deliver;
    }

    recipe monotonic[Int res] {
        res = __exposed.monotonic();
        deliver;
    }

    recipe elapsed[Int res] (Int& since) {
        res = __exposed.elapsed(since);
        deliver;
    }

    func sleep(Int& milliseconds) {
        __exposed.sleep(milliseconds);
    }

    recipe year[Int res] (Int& stamp) {
        res = __exposed.year(stamp);
        deliver;
    }

    recipe month[Int res] (Int& stamp) {
        res = __exposed.month(stamp);
        deliver;
    }

    recipe day[Int res] (Int& stamp) {
        res = __exposed.day(stamp);
        deliver;
    }

    recipe hour[Int res] (Int& stamp) {
        res = __exposed.hour(stamp);
        deliver;
    }

    recipe minute[Int res] (Int& stamp) {
        res = __exposed.minute(stamp);
        deliver;
    }

    recipe second[Int res] (Int& stamp) {
        res = __exposed.second(stamp);
        deliver;
    }

    recipe weekday[Int res] (Int& stamp) {
        res = __exposed.weekday(stamp);
        deliver;
    }

    recipe dayOfYear[Int res] (Int& stamp) {
        res = __exposed.dayOfYear(stamp);
        deliver;
    }

    recipe isLeapYear[Bool res] (Int& fullYear) {
        res = __exposed.isLeapYear(fullYear);
        deliver;
    }

    recipe daysInMonth[Int res] (Int& fullYear, Int& monthNumber) {
        res = __exposed.daysInMonth(fullYear, monthNumber);
        deliver;
    }

    recipe make[Int res] (Int& fullYear, Int& monthNumber, Int& dayOfMonth, Int& hours = 0, Int& minutes = 0, Int& seconds = 0) {
        res = __exposed.make(fullYear, monthNumber, dayOfMonth, hours, minutes, seconds);
        deliver;
    }

    recipe format[String res] (Int& stamp, String& pattern = "%Y-%m-%d %H:%M:%S") {
        res = __exposed.format(stamp, pattern);
        deliver;
    }

    recipe formatUtc[String res] (Int& stamp, String& pattern = "%Y-%m-%d %H:%M:%S") {
        res = __exposed.formatUtc(stamp, pattern);
        deliver;
    }

    recipe iso[String res] (Int& stamp) {
        res = __exposed.iso(stamp);
        deliver;
    }

    recipe duration[String res] (Int& milliseconds) {
        res = __exposed.duration(milliseconds);
        deliver;
    }
}
