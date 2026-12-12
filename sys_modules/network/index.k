main module network {
    recipe lastError[String res] {
        res = __exposed.lastError();
        deliver;
    }

    recipe errorKind[String res] {
        res = __exposed.errorKind();
        deliver;
    }

    func clearError {
        __exposed.clearError();
    }

    recipe tlsAvailable[Bool res] {
        res = __exposed.tlsAvailable();
        deliver;
    }

    recipe tlsLibrary[String res] {
        res = __exposed.tlsLibrary();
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

    recipe urlPart[String res] (String& url, String& part) {
        res = __exposed.urlPart(url, part);
        deliver;
    }

    recipe resolveUrl[String res] (String& base, String& reference) {
        res = __exposed.resolveUrl(base, reference);
        deliver;
    }

    recipe buildQuery[String res] (Vector<String>& names, Vector<String>& values) {
        res = __exposed.buildQuery(names, values);
        deliver;
    }

    recipe newRequest[Int res] (String& method, String& url) {
        res = __exposed.newRequest(method, url);
        deliver;
    }

    func setHeader(Int& request, String& name, String& value) {
        __exposed.setHeader(request, name, value);
    }

    func addHeader(Int& request, String& name, String& value) {
        __exposed.addHeader(request, name, value);
    }

    func setBody(Int& request, String& data) {
        __exposed.setBody(request, data);
    }

    func setBodyFile(Int& request, String& path) {
        __exposed.setBodyFile(request, path);
    }

    func setOutputFile(Int& request, String& path) {
        __exposed.setOutputFile(request, path);
    }

    func setQuery(Int& request, String& name, String& value) {
        __exposed.setQuery(request, name, value);
    }

    func setTimeout(Int& request, Int& ms) {
        __exposed.setTimeout(request, ms);
    }

    func setConnectTimeout(Int& request, Int& ms) {
        __exposed.setConnectTimeout(request, ms);
    }

    func setMaxRedirects(Int& request, Int& count) {
        __exposed.setMaxRedirects(request, count);
    }

    func setMaxBodySize(Int& request, Int& bytes) {
        __exposed.setMaxBodySize(request, bytes);
    }

    func setVerifyTls(Int& request, Bool& verify) {
        __exposed.setVerifyTls(request, verify);
    }

    func setCaFile(Int& request, String& path) {
        __exposed.setCaFile(request, path);
    }

    func setBasicAuth(Int& request, String& user, String& password) {
        __exposed.setBasicAuth(request, user, password);
    }

    func setBearer(Int& request, String& token) {
        __exposed.setBearer(request, token);
    }

    recipe sendRequest[Int res] (Int& request) {
        res = __exposed.sendRequest(request);
        deliver;
    }

    func releaseRequest(Int& request) {
        __exposed.releaseRequest(request);
    }

    recipe get[Int res] (String& url) {
        res = __exposed.get(url);
        deliver;
    }

    recipe head[Int res] (String& url) {
        res = __exposed.head(url);
        deliver;
    }

    recipe del[Int res] (String& url) {
        res = __exposed.del(url);
        deliver;
    }

    recipe post[Int res] (String& url, String& data, String& contentType = "application/octet-stream") {
        res = __exposed.post(url, data, contentType);
        deliver;
    }

    recipe put[Int res] (String& url, String& data, String& contentType = "application/octet-stream") {
        res = __exposed.put(url, data, contentType);
        deliver;
    }

    recipe patch[Int res] (String& url, String& data, String& contentType = "application/octet-stream") {
        res = __exposed.patch(url, data, contentType);
        deliver;
    }

    recipe fetch[Int res] (String& method, String& url, Vector<String>& headerLines, String& data) {
        res = __exposed.fetch(method, url, headerLines, data);
        deliver;
    }

    recipe download[Int res] (String& url, String& path) {
        res = __exposed.download(url, path);
        deliver;
    }

    recipe status[Int res] (Int& response) {
        res = __exposed.status(response);
        deliver;
    }

    recipe statusText[String res] (Int& response) {
        res = __exposed.statusText(response);
        deliver;
    }

    recipe isSuccess[Bool res] (Int& response) {
        res = __exposed.isSuccess(response);
        deliver;
    }

    recipe body[String res] (Int& response) {
        res = __exposed.body(response);
        deliver;
    }

    recipe bodySize[Int res] (Int& response) {
        res = __exposed.bodySize(response);
        deliver;
    }

    recipe header[String res] (Int& response, String& name) {
        res = __exposed.header(response, name);
        deliver;
    }

    recipe headerValues[Vector<String> res] (Int& response, String& name) {
        res = __exposed.headerValues(response, name);
        deliver;
    }

    recipe hasHeader[Bool res] (Int& response, String& name) {
        res = __exposed.hasHeader(response, name);
        deliver;
    }

    recipe headers[Vector<String> res] (Int& response) {
        res = __exposed.headers(response);
        deliver;
    }

    recipe finalUrl[String res] (Int& response) {
        res = __exposed.finalUrl(response);
        deliver;
    }

    recipe redirectCount[Int res] (Int& response) {
        res = __exposed.redirectCount(response);
        deliver;
    }

    recipe elapsedMs[Int res] (Int& response) {
        res = __exposed.elapsedMs(response);
        deliver;
    }

    func releaseResponse(Int& response) {
        __exposed.releaseResponse(response);
    }

    recipe tcpConnect[Int res] (String& host, Int& port, Int& timeoutMs = 10000, Bool& tls = false) {
        res = __exposed.tcpConnect(host, port, timeoutMs, tls);
        deliver;
    }

    recipe tcpSend[Int res] (Int& connection, String& data) {
        res = __exposed.tcpSend(connection, data);
        deliver;
    }

    recipe tcpReceive[String res] (Int& connection, Int& maxBytes = 65536, Int& timeoutMs = 5000) {
        res = __exposed.tcpReceive(connection, maxBytes, timeoutMs);
        deliver;
    }

    recipe tcpReceiveLine[String res] (Int& connection, Int& timeoutMs = 5000) {
        res = __exposed.tcpReceiveLine(connection, timeoutMs);
        deliver;
    }

    recipe tcpIsOpen[Bool res] (Int& connection) {
        res = __exposed.tcpIsOpen(connection);
        deliver;
    }

    func tcpClose(Int& connection) {
        __exposed.tcpClose(connection);
    }

    recipe startServer[Int res] (String& host, Int& port) {
        res = __exposed.startServer(host, port);
        deliver;
    }

    recipe serverPort[Int res] (Int& server) {
        res = __exposed.serverPort(server);
        deliver;
    }

    recipe acceptRequest[Int res] (Int& server, Int& timeoutMs) {
        res = __exposed.acceptRequest(server, timeoutMs);
        deliver;
    }

    recipe requestMethod[String res] (Int& request) {
        res = __exposed.requestMethod(request);
        deliver;
    }

    recipe requestTarget[String res] (Int& request) {
        res = __exposed.requestTarget(request);
        deliver;
    }

    recipe requestPath[String res] (Int& request) {
        res = __exposed.requestPath(request);
        deliver;
    }

    recipe requestQuery[String res] (Int& request) {
        res = __exposed.requestQuery(request);
        deliver;
    }

    recipe requestParam[String res] (Int& request, String& name) {
        res = __exposed.requestParam(request, name);
        deliver;
    }

    recipe requestHeader[String res] (Int& request, String& name) {
        res = __exposed.requestHeader(request, name);
        deliver;
    }

    recipe requestHeaders[Vector<String> res] (Int& request) {
        res = __exposed.requestHeaders(request);
        deliver;
    }

    recipe requestBody[String res] (Int& request) {
        res = __exposed.requestBody(request);
        deliver;
    }

    recipe clientAddress[String res] (Int& request) {
        res = __exposed.clientAddress(request);
        deliver;
    }

    recipe respond[Bool res] (Int& request, Int& status, Vector<String>& headerLines, String& data) {
        res = __exposed.respond(request, status, headerLines, data);
        deliver;
    }

    func closeConnection(Int& request) {
        __exposed.closeConnection(request);
    }

    func stopServer(Int& server) {
        __exposed.stopServer(server);
    }
}
