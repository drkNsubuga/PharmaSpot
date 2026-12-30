const crypto = require("crypto");

const TOKEN_HEADER = "x-access-token";
const SESSION_TTL_MS = 12 * 60 * 60 * 1000; // idle time before a new login is needed
const PERMISSIONS = [
    "perm_products",
    "perm_categories",
    "perm_transactions",
    "perm_users",
    "perm_settings",
];

// Kept in memory on purpose: restarting the server signs everyone out.
const sessions = new Map();

/** Remove secrets before a user record leaves the server. */
function publicUser(user) {
    if (!user) return user;
    const { password, pass, ...safe } = user;
    return safe;
}

function createSession(user, mustChangePassword = false) {
    const token = crypto.randomBytes(32).toString("hex");
    sessions.set(token, {
        token,
        user: publicUser(user),
        mustChangePassword,
        lastSeen: Date.now(),
    });
    return token;
}

function getSession(token) {
    const session = token && sessions.get(token);
    if (!session) return null;
    if (Date.now() - session.lastSeen > SESSION_TTL_MS) {
        sessions.delete(token);
        return null;
    }
    session.lastSeen = Date.now();
    return session;
}

function destroySession(token) {
    sessions.delete(token);
}

/** Sign a user out everywhere, optionally keeping one session alive. */
function destroyUserSessions(userId, exceptToken) {
    for (const [token, session] of sessions) {
        if (session.user._id === userId && token !== exceptToken) {
            sessions.delete(token);
        }
    }
}

/** Apply changed permissions to a user's active sessions straight away. */
function refreshUserSessions(user) {
    for (const session of sessions.values()) {
        if (session.user._id === user._id) session.user = publicUser(user);
    }
}

/** Middleware: reject requests without a valid session. */
function requireAuth(req, res, next) {
    const session = getSession(req.get(TOKEN_HEADER));
    if (!session) {
        return res.status(401).json({
            error: "Unauthorized",
            message: "Please log in to continue.",
        });
    }
    req.session = session;
    if (session.mustChangePassword && req.path !== "/change-password") {
        return res.status(403).json({
            error: "Password change required",
            message: "Please choose a new password before continuing.",
        });
    }
    next();
}

/** Middleware: require one of the perm_* flags. */
function requirePermission(permission) {
    return (req, res, next) => {
        if (req.session && req.session.user[permission] == 1) return next();
        res.status(403).json({
            error: "Forbidden",
            message: "You do not have permission to do this.",
        });
    };
}

module.exports = {
    PERMISSIONS,
    publicUser,
    createSession,
    destroySession,
    destroyUserSessions,
    refreshUserSessions,
    requireAuth,
    requirePermission,
};
