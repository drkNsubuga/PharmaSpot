const app = require("express")();
const bodyParser = require("body-parser");
const Datastore =  require('@seald-io/nedb');
const { requireAuth, requirePermission } = require("./auth");
const path = require("path");
const appName = process.env.APPNAME;
const appData = process.env.APPDATA;
const dbPath = path.join(
    appData,
    appName,
    "server",
    "databases",
    "categories.db",
);

app.use(bodyParser.json());
app.use(requireAuth);

module.exports = app;

let categoryDB = new Datastore({
    filename: dbPath,
    autoload: true,
});

categoryDB.ensureIndex({ fieldName: "_id", unique: true });

/**
 * GET endpoint: Get the welcome message for the Category API.
 *
 * @param {Object} req  request object.
 * @param {Object} res  response object.
 * @returns {void}
 */
app.get("/", function (req, res) {
    res.send("Category API");
});

/**
 * GET endpoint: Get details of all categories.
 *
 * @param {Object} req  request object.
 * @param {Object} res  response object.
 * @returns {void}
 */
app.get("/all", function (req, res) {
    categoryDB.find({}, function (err, docs) {
        res.send(docs);
    });
});

/**
 * POST endpoint: Create a new category.
 *
 * @param {Object} req  request object with new category data in the body.
 * @param {Object} res  response object.
 * @returns {void}
 */
app.post("/category", requirePermission("perm_categories"), function (req, res) {
    let newCategory = {
        _id: Date.now(),
        name: String(req.body.name || "").trim(),
    };
    categoryDB.insert(newCategory, function (err, category) {
            if (err) {
                    console.error(err);
                    res.status(500).json({
                        error: "Internal Server Error",
                        message: "An unexpected error occurred.",
                    });
                }
        else{res.sendStatus(200);}
    });
});

/**
 * DELETE endpoint: Delete a category by category ID.
 *
 * @param {Object} req  request object with category ID as a parameter.
 * @param {Object} res  response object.
 * @returns {void}
 */
app.delete("/category/:categoryId", requirePermission("perm_categories"), function (req, res) {
    categoryDB.remove(
        {
            _id: parseInt(req.params.categoryId),
        },
        function (err, numRemoved) {
                if (err) {
                    console.error(err);
                    res.status(500).json({
                        error: "Internal Server Error",
                        message: "An unexpected error occurred.",
                    });
                }
            else{res.sendStatus(200);}
        },
    );
});

/**
 * PUT endpoint: Update category details.
 *
 * @param {Object} req  request object with updated category data in the body.
 * @param {Object} res  response object.
 * @returns {void}
 */
app.put("/category", requirePermission("perm_categories"), function (req, res) {
    categoryDB.update(
        {
            _id: parseInt(req.body.id),
        },
        { $set: { name: String(req.body.name || "").trim() } },
        {},
        function (err, numReplaced, category) {
                if (err) {
                    console.error(err);
                    res.status(500).json({
                        error: "Internal Server Error",
                        message: "An unexpected error occurred.",
                    });
                }
            else{res.sendStatus(200);}
        },
    );
});