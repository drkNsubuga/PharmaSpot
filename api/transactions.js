const app = require("express")();
const Datastore = require("@seald-io/nedb");
const Inventory = require("./inventory");
const { requireAuth, requirePermission } = require("./auth");
const path = require("path");
const dbPath = path.join(
  process.env.APPDATA,
  process.env.APPNAME,
  "server",
  "databases",
  "transactions.db",
);

module.exports = app;

const transactionsDB = new Datastore({ filename: dbPath, autoload: true });
transactionsDB.ensureIndex({ fieldName: "_id", unique: true });

function serverError(res, err) {
  console.error(err);
  res.status(500).json({
    error: "Internal Server Error",
    message: "An unexpected error occurred.",
  });
}

/**
 * A sale is complete when it is not on hold and the payment covers the total.
 * Amounts arrive as text, so they must be compared as numbers.
 */
function isPaid(transaction) {
  return (
    Number(transaction.status) === 1 &&
    parseFloat(transaction.paid) >= parseFloat(transaction.total)
  );
}

function isValid(transaction) {
  return (
    !!transaction &&
    transaction._id !== undefined &&
    Array.isArray(transaction.items) &&
    transaction.items.every((item) => Number(item.quantity) > 0)
  );
}

app.use(requireAuth);

/** GET: welcome message. */
app.get("/", (req, res) => res.send("Transactions API"));

/** GET: all transactions. */
app.get("/all", requirePermission("perm_transactions"), async (req, res) => {
  try {
    res.send(await transactionsDB.findAsync({}));
  } catch (err) {
    serverError(res, err);
  }
});

/** GET: orders on hold with a reference. */
app.get("/on-hold", async (req, res) => {
  try {
    res.send(
      await transactionsDB.findAsync({ status: 0, ref_number: { $ne: "" } }),
    );
  } catch (err) {
    serverError(res, err);
  }
});

/** GET: orders on hold for a customer, without a reference. */
app.get("/customer-orders", async (req, res) => {
  try {
    res.send(
      await transactionsDB.findAsync({
        status: 0,
        ref_number: "",
        customer: { $nin: ["0", 0] },
      }),
    );
  } catch (err) {
    serverError(res, err);
  }
});

/** GET: transactions by date range, status, and optionally user and till. */
app.get("/by-date", requirePermission("perm_transactions"), async (req, res) => {
  try {
    const query = {
      date: {
        $gte: new Date(req.query.start).toJSON(),
        $lte: new Date(req.query.end).toJSON(),
      },
      status: parseInt(req.query.status),
    };
    if (req.query.user != 0) query.user_id = parseInt(req.query.user);
    if (req.query.till != 0) {
      // Network terminals save their till number as text.
      query.till = { $in: [parseInt(req.query.till), String(req.query.till)] };
    }
    res.send(await transactionsDB.findAsync(query));
  } catch (err) {
    serverError(res, err);
  }
});

/** POST: save a new sale or a held order. */
app.post("/new", async (req, res) => {
  if (!isValid(req.body)) {
    return res
      .status(400)
      .json({ error: "Invalid order", message: "The order is not valid." });
  }
  try {
    const transaction = await transactionsDB.insertAsync(req.body);
    if (isPaid(transaction)) {
      await Inventory.decrementInventory(transaction.items);
    }
    res.sendStatus(200);
  } catch (err) {
    serverError(res, err);
  }
});

/** PUT: update a held order, or complete it. Completed sales cannot be changed. */
app.put("/new", async (req, res) => {
  if (!isValid(req.body)) {
    return res
      .status(400)
      .json({ error: "Invalid order", message: "The order is not valid." });
  }
  try {
    // status: 0 in the query makes sure an order can only be completed once.
    const { numAffected } = await transactionsDB.updateAsync(
      { _id: req.body._id, status: 0 },
      req.body,
      {},
    );
    if (!numAffected) {
      return res.status(409).json({
        error: "Order closed",
        message: "This order was already completed or deleted.",
      });
    }
    if (isPaid(req.body)) {
      await Inventory.decrementInventory(req.body.items);
    }
    res.sendStatus(200);
  } catch (err) {
    serverError(res, err);
  }
});

/** POST: delete a held order. Completed sales are kept. */
app.post("/delete", async (req, res) => {
  try {
    const numRemoved = await transactionsDB.removeAsync(
      { _id: req.body.orderId, status: 0 },
      {},
    );
    if (!numRemoved) {
      return res.status(409).json({
        error: "Order closed",
        message: "Completed sales cannot be deleted.",
      });
    }
    res.sendStatus(200);
  } catch (err) {
    serverError(res, err);
  }
});

/** GET: one transaction. */
app.get(
  "/:transactionId",
  requirePermission("perm_transactions"),
  async (req, res) => {
    try {
      const id = req.params.transactionId;
      res.send(
        await transactionsDB.findOneAsync({ _id: { $in: [Number(id), id] } }),
      );
    } catch (err) {
      serverError(res, err);
    }
  },
);
