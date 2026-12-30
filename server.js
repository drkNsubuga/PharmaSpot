const http = require("http");
const express = require("express")();
const server = http.createServer(express);
const bodyParser = require("body-parser");
const pkg = require("./package.json");
const { app } = require("electron");
const Store = require("electron-store");
process.env.APPDATA = app.getPath("appData");
process.env.APPNAME = pkg.name;
const PORT = Number(process.env.PORT || 3210);
const LOCAL_ONLY = "127.0.0.1";
const ALL_INTERFACES = "0.0.0.0";

express.use(bodyParser.json({ limit: "2mb" }));
express.use(bodyParser.urlencoded({ extended: false }));

express.all("/*", function (req, res, next) {
    // Any origin may ask, but every endpoint needs a session token.
    res.header("Access-Control-Allow-Origin", "*");
    res.header("Access-Control-Allow-Methods", "GET,PUT,POST,DELETE,OPTIONS");
    res.header("Access-Control-Allow-Headers", "Content-type,Accept,X-Access-Token");
    if (req.method == "OPTIONS") {
        res.status(200).end();
    } else {
        next();
    }
});

express.get("/", function (req, res) {
    res.send("POS Server Online.");
});

express.use("/api/inventory", require("./api/inventory"));
express.use("/api/customers", require("./api/customers"));
express.use("/api/categories", require("./api/categories"));
express.use("/api/settings", require("./api/settings"));
express.use("/api/users", require("./api/users"));
express.use("/api", require("./api/transactions"));

/** Only a "Network Point of Sale Server" accepts connections from other computers. */
function wantedHost() {
    const settings = new Store().get("settings");
    return settings && settings.app === "Network Point of Sale Server"
        ? ALL_INTERFACES
        : LOCAL_ONLY;
}

let currentHost;
function listen() {
    currentHost = wantedHost();
    server.listen(PORT, currentHost, () => {
        process.env.PORT = server.address().port;
        console.log(`Listening on ${currentHost}:${process.env.PORT}`);
    });
}

function stop(callback) {
    server.close(callback);
    server.closeAllConnections();
}

/** Re-open the server if the network setting changed. */
function applyNetworkSetting(callback) {
    if (wantedHost() === currentHost) return callback();
    stop(() => {
        listen();
        server.once("listening", callback);
    });
}

/**
 * Restarts the server process.
 */
function restartServer() {
    stop(() => {
        // Remove cached modules so require() reloads them
        const apiFolder = require("path").join(__dirname, "api");
        Object.keys(require.cache).forEach((key) => {
            if (key.startsWith(apiFolder) || key === __filename) {
                delete require.cache[key];
            }
        });
        // Re-require server.js to restart everything
        require("./server");
    });
}

listen();

module.exports = { restartServer, applyNetworkSetting };
