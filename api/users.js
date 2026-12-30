const app = require("express")();
const Datastore = require("@seald-io/nedb");
const bcrypt = require("bcrypt");
const rateLimit = require("express-rate-limit");
const validator = require("validator");
const path = require("path");
const {
    PERMISSIONS,
    publicUser,
    createSession,
    destroySession,
    destroyUserSessions,
    refreshUserSessions,
    requireAuth,
    requirePermission,
} = require("./auth");

const saltRounds = 10;
const ADMIN_ID = 1;
const DEFAULT_PASSWORD = "admin";
const MIN_PASSWORD_LENGTH = 6;
const dbPath = path.join(
    process.env.APPDATA,
    process.env.APPNAME,
    "server",
    "databases",
    "users.db",
);

module.exports = app;

const usersDB = new Datastore({ filename: dbPath, autoload: true });
usersDB.ensureIndex({ fieldName: "username", unique: true });

// Slow down password guessing. Successful logins are not counted.
const loginLimiter = rateLimit({
    windowMs: 15 * 60 * 1000,
    max: 20,
    skipSuccessfulRequests: true,
    requestWasSuccessful: (req, res) => res.locals.loginOk === true,
    message: {
        auth: false,
        message: "Too many failed logins. Please try again in 15 minutes.",
    },
});

const text = (value) => (typeof value === "string" ? value.trim() : "");

function serverError(res, err) {
    console.error(err);
    res.status(500).json({
        error: "Internal Server Error",
        message: "An unexpected error occurred.",
    });
}

function badRequest(res, message) {
    res.status(400).json({ error: "Invalid details", message });
}

function passwordProblem(password) {
    if (typeof password !== "string" || password.length < MIN_PASSWORD_LENGTH) {
        return `The password must have at least ${MIN_PASSWORD_LENGTH} characters.`;
    }
    if (password.toLowerCase() === DEFAULT_PASSWORD) {
        return "Please choose a different password.";
    }
    return null;
}

/** GET: welcome message. */
app.get("/", (req, res) => res.send("Users API"));

/** GET: create the default admin on first run. The password must then be changed at login. */
app.get("/check", async (req, res) => {
    try {
        if (!(await usersDB.findOneAsync({ _id: ADMIN_ID }))) {
            const admin = {
                _id: ADMIN_ID,
                username: "admin",
                fullname: "Administrator",
                status: "",
                password: await bcrypt.hash(DEFAULT_PASSWORD, saltRounds),
            };
            PERMISSIONS.forEach((perm) => (admin[perm] = 1));
            try {
                await usersDB.insertAsync(admin);
            } catch (err) {
                // A parallel request created it first.
                if (err.errorType !== "uniqueViolated") throw err;
            }
        }
        res.json({ ready: true });
    } catch (err) {
        serverError(res, err);
    }
});

/** POST: log in and receive a session token. */
app.post("/login", loginLimiter, async (req, res) => {
    try {
        const { username, password } = req.body;
        if (typeof username !== "string" || typeof password !== "string") {
            return res.send({ auth: false });
        }
        const user = await usersDB.findOneAsync({
            username: { $in: [username, validator.escape(username)] },
        });
        if (!user || !(await bcrypt.compare(password, user.password))) {
            return res.send({ auth: false });
        }
        res.locals.loginOk = true;
        await usersDB.updateAsync(
            { _id: user._id },
            { $set: { status: "Logged In_" + new Date() } },
            {},
        );
        const mustChangePassword = password === DEFAULT_PASSWORD || password === "";
        res.send({
            ...publicUser(user),
            auth: true,
            token: createSession(user, mustChangePassword),
            must_change_password: mustChangePassword,
        });
    } catch (err) {
        serverError(res, err);
    }
});

// Everything below needs a logged-in user.
app.use(requireAuth);

/** POST: change your own password. */
app.post("/change-password", async (req, res) => {
    try {
        const problem = passwordProblem(req.body.password);
        if (problem) return badRequest(res, problem);
        const userId = req.session.user._id;
        const password = await bcrypt.hash(req.body.password, saltRounds);
        await usersDB.updateAsync({ _id: userId }, { $set: { password } }, {});
        req.session.mustChangePassword = false;
        destroyUserSessions(userId, req.session.token);
        res.sendStatus(200);
    } catch (err) {
        serverError(res, err);
    }
});

/** GET: one user, without the password. */
app.get("/user/:userId", async (req, res) => {
    try {
        res.send(
            publicUser(
                await usersDB.findOneAsync({ _id: parseInt(req.params.userId) }),
            ),
        );
    } catch (err) {
        serverError(res, err);
    }
});

/** GET: all users, without passwords. */
app.get("/all", async (req, res) => {
    try {
        res.send((await usersDB.findAsync({})).map(publicUser));
    } catch (err) {
        serverError(res, err);
    }
});

/** GET: log out the current user. */
app.get("/logout/:userId", async (req, res) => {
    try {
        await usersDB.updateAsync(
            { _id: req.session.user._id },
            { $set: { status: "Logged Out_" + new Date() } },
            {},
        );
        destroySession(req.session.token);
        res.sendStatus(200);
    } catch (err) {
        serverError(res, err);
    }
});

/** DELETE: remove a user. */
app.delete("/user/:userId", requirePermission("perm_users"), async (req, res) => {
    try {
        const userId = parseInt(req.params.userId);
        if (userId === ADMIN_ID || userId === req.session.user._id) {
            return badRequest(res, "This account cannot be deleted.");
        }
        await usersDB.removeAsync({ _id: userId }, {});
        destroyUserSessions(userId);
        res.sendStatus(200);
    } catch (err) {
        serverError(res, err);
    }
});

/** POST: create a user, or update one. A blank password keeps the current one. */
app.post("/post", async (req, res) => {
    try {
        const me = req.session.user;
        const isNew = req.body.id === "" || req.body.id === undefined;
        const userId = isNew ? null : parseInt(req.body.id);
        const isSelf = userId === me._id;

        if (!isSelf && me.perm_users != 1) {
            return res.status(403).json({
                error: "Forbidden",
                message: "You do not have permission to do this.",
            });
        }
        if (userId === ADMIN_ID && !isSelf) {
            return badRequest(res, "Only the administrator can edit this account.");
        }

        const user = {
            fullname: text(req.body.fullname),
            username: text(req.body.username),
        };
        if (!user.fullname || !user.username) {
            return badRequest(res, "Name and username are required.");
        }

        if (isNew || req.body.password) {
            const problem = passwordProblem(req.body.password);
            if (problem) return badRequest(res, problem);
            user.password = await bcrypt.hash(req.body.password, saltRounds);
        }

        // Nobody can change their own permissions.
        if (!isSelf) {
            PERMISSIONS.forEach((perm) => {
                user[perm] = req.body[perm] === "on" || req.body[perm] == 1 ? 1 : 0;
            });
        }

        if (isNew) {
            user._id = Date.now();
            user.status = "";
            return res.send(publicUser(await usersDB.insertAsync(user)));
        }

        const { numAffected, affectedDocuments } = await usersDB.updateAsync(
            { _id: userId },
            { $set: user },
            { returnUpdatedDocs: true },
        );
        if (!numAffected) return badRequest(res, "This user no longer exists.");
        if (user.password) {
            destroyUserSessions(userId, isSelf ? req.session.token : undefined);
        }
        refreshUserSessions(affectedDocuments);
        res.sendStatus(200);
    } catch (err) {
        if (err.errorType === "uniqueViolated") {
            return badRequest(res, "This username is already taken.");
        }
        serverError(res, err);
    }
});
