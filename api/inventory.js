const app = require("express")();
const bodyParser = require("body-parser");
const Datastore = require("@seald-io/nedb");
const sanitizeFilename = require('sanitize-filename');
const multer = require("multer");
const fs = require("fs");
const path = require("path");
const { filterFile, imageExtension } = require('../assets/js/utils');
const { requireAuth, requirePermission } = require("./auth");
const maxFileSize = 2097152 //2MB = 2*1024*1024
const validator = require("validator");
const appName = process.env.APPNAME;
const appData = process.env.APPDATA;
const dbPath = path.join(
    appData,
    appName,
    "server",
    "databases",
    "inventory.db",
);

const storage = multer.diskStorage({
    destination: path.join(appData, appName, "uploads"),
    filename: function (req, file, callback) {
        callback(null, Date.now() + imageExtension(file.mimetype));
    },
});

const upload = multer({
  storage: storage,
  limits: { fileSize: maxFileSize },
  fileFilter: filterFile,
}).single("imagename");


app.use(bodyParser.json());
app.use(requireAuth);

module.exports = app;

let inventoryDB = new Datastore({
    filename: dbPath,
    autoload: true,
});

inventoryDB.ensureIndex({ fieldName: "_id", unique: true });

function generateUniqueProductId(callback) {
    let candidateId = Number(`${Date.now()}${Math.floor(Math.random() * 1000).toString().padStart(3, "0")}`);

    inventoryDB.findOne({ _id: candidateId }, function (err, existingProduct) {
        if (err) {
            callback(err);
            return;
        }

        if (existingProduct) {
            generateUniqueProductId(callback);
            return;
        }

        callback(null, candidateId);
    });
}

/**
 * GET endpoint: Get the welcome message for the Inventory API.
 *
 * @param {Object} req request object.
 * @param {Object} res response object.
 * @returns {void}
 */
app.get("/", function (req, res) {
    res.send("Inventory API");
});

/**
 * GET endpoint: Get product details by product ID.
 *
 * @param {Object} req request object with product ID as a parameter.
 * @param {Object} res response object.
 * @returns {void}
 */
app.get("/product/:productId", function (req, res) {
    if (!req.params.productId) {
        res.status(500).send("ID field is required.");
    } else {
        inventoryDB.findOne(
            {
                _id: parseInt(req.params.productId),
            },
            function (err, product) {
                res.send(product);
            },
        );
    }
});

/**
 * GET endpoint: Get details of all products.
 *
 * @param {Object} req request object.
 * @param {Object} res response object.
 * @returns {void}
 */
app.get("/products", function (req, res) {
    inventoryDB.find({}, function (err, docs) {
        res.send(docs);
    });
});

/**
 * POST endpoint: Create or update a product.
 *
 * @param {Object} req request object with product data in the body.
 * @param {Object} res response object.
 * @returns {void}
 */
app.post("/product", requirePermission("perm_products"), function (req, res) {
    upload(req, res, function (err) {

        if (err) {
            if (err instanceof multer.MulterError) {
                console.error('Upload Error:', err);
                return res.status(400).json({
                    error: 'Upload Error',
                    message: err.message,
                });
            } else {
                console.error('Unknown Error:', err);
                return res.status(500).json({
                    error: 'Internal Server Error',
                    message: err.message,
                });
            }
        }

    let image = "";

    if (validator.escape(req.body.img) !== "") {
        image = sanitizeFilename(req.body.img);
    }

    if (req.file) {
        image = sanitizeFilename(req.file.filename);
    }


    if (validator.escape(req.body.remove) === "1" && image !== "" && !req.file) {
            try {
                let imgPath = path.join(
                appData,
                appName,
                "uploads",
                image,
                );

                fs.rmSync(imgPath, { force: true });
                image = "";

            } catch (err) {
                // The product can still be saved without removing the old image.
                console.error(err);
            }

        }

    let Product = {
        _id: parseInt(validator.escape(req.body.id)),
        // Kept as text: codes can start with 0 and contain letters.
        barcode: validator.escape(String(req.body.barcode || "").trim()),
        expirationDate: validator.escape(req.body.expirationDate),
        price: validator.escape(req.body.price),
        category: validator.escape(req.body.category),
        supplier: validator.escape(req.body.supplier || ""),
        quantity:
            validator.escape(req.body.quantity) == ""
                ? 0
                : validator.escape(req.body.quantity),
        name: validator.escape(req.body.name),
        stock: req.body.stock === "on" ? 0 : 1,
        minStock: validator.escape(req.body.minStock),
        img: image,
    };

    if (validator.escape(req.body.id) === "") {
        generateUniqueProductId(function (idErr, productId) {
            if (idErr) {
                console.error(idErr);
                res.status(500).json({
                    error: "Internal Server Error",
                    message: "An unexpected error occurred.",
                });
                return;
            }

            Product._id = productId;
            inventoryDB.insert(Product, function (err, product) {
                if (err) {
                    console.error(err);
                    res.status(500).json({
                        error: "Internal Server Error",
                        message: "An unexpected error occurred.",
                    });
                } else {
                    res.sendStatus(200);
                }
            });
        });
    } else {
        inventoryDB.update(
            {
                _id: parseInt(validator.escape(req.body.id)),
            },
            Product,
            {},
            function (err, numReplaced, product) {
                if (err) {
                    console.error(err);
                    res.status(500).json({
                        error: "Internal Server Error",
                        message: "An unexpected error occurred.",
                    });
                } else {
                    res.sendStatus(200);
                }
            },
        );
    }
    });
});

/**
 * DELETE endpoint: Delete a product by product ID.
 *
 * @param {Object} req request object with product ID as a parameter.
 * @param {Object} res response object.
 * @returns {void}
 */
app.delete("/product/:productId", requirePermission("perm_products"), function (req, res) {
    inventoryDB.remove(
        {
            _id: parseInt(req.params.productId),
        },
        function (err, numRemoved) {
            if (err) {
                console.error(err);
                res.status(500).json({
                    error: "Internal Server Error",
                    message: "An unexpected error occurred.",
                });
            } else {
                res.sendStatus(200);
            }
        },
    );
});

/**
 * POST endpoint: Find a product by SKU code.
 *
 * @param {Object} req request object with SKU code in the body.
 * @param {Object} res response object.
 * @returns {void}
 */

app.post("/product/sku", function (req, res) {
    const sku = validator.escape(String(req.body.skuCode || "").trim());
    // Versions before 1.6 stored barcodes as numbers.
    const codes = /^\d+$/.test(sku) ? [sku, Number(sku)] : [sku];
    inventoryDB.findOne({ barcode: { $in: codes } }, function (err, doc) {
        if (err) {
            console.error(err);
            res.status(500).json({
                error: "Internal Server Error",
                message: "An unexpected error occurred.",
            });
        } else {
            res.send(doc);
        }
    });
});

// Stock changes run one after another, so two sales cannot overwrite each other.
let stockQueue = Promise.resolve();

/**
 * Decrement inventory quantities based on a list of products in a transaction.
 *
 * @param {Array} products - List of products in the transaction.
 * @returns {Promise<void>} resolves when the stock is saved.
 */
app.decrementInventory = function (products) {
    const job = stockQueue.then(async () => {
        for (const sold of products) {
            const product = await inventoryDB.findOneAsync({
                _id: parseInt(sold.id),
            });
            if (!product || !Number(product.quantity)) continue;
            await inventoryDB.updateAsync(
                { _id: product._id },
                {
                    $set: {
                        quantity: Number(product.quantity) - Number(sold.quantity),
                    },
                },
                {},
            );
        }
    });
    stockQueue = job.catch(() => {});
    return job;
};
