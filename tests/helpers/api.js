const express = require("express");
const fs = require("fs");
const os = require("os");
const path = require("path");

/** Starts the real API on a random local port with an empty database. */
async function startApi() {
  const dataFolder = fs.mkdtempSync(path.join(os.tmpdir(), "pharmaspot-test-"));
  process.env.APPDATA = dataFolder;
  process.env.APPNAME = "PharmaSpot";

  const app = express();
  app.use(express.json());
  for (const name of ["inventory", "customers", "categories", "settings", "users"]) {
    app.use(`/api/${name}`, require(`../../api/${name}`));
  }
  app.use("/api", require("../../api/transactions"));

  const server = await new Promise((resolve) => {
    const s = app.listen(0, "127.0.0.1", () => resolve(s));
  });
  const base = `http://127.0.0.1:${server.address().port}/api/`;

  async function call(method, url, { body, form, token } = {}) {
    const headers = {};
    if (token) headers["X-Access-Token"] = token;
    if (body) headers["Content-Type"] = "application/json";
    const response = await fetch(base + url, {
      method,
      headers,
      body: form || (body && JSON.stringify(body)),
    });
    const text = await response.text();
    let data = text;
    try {
      data = JSON.parse(text);
    } catch {}
    return { status: response.status, data };
  }

  /** First-run admin with the default password already replaced. */
  async function loginAsAdmin() {
    await call("GET", "users/check");
    const { data } = await call("POST", "users/login", {
      body: { username: "admin", password: "admin" },
    });
    await call("POST", "users/change-password", {
      token: data.token,
      body: { password: "s3cure-pass" },
    });
    return data.token;
  }

  async function addProduct(token, overrides = {}, image) {
    const form = new FormData();
    const fields = {
      id: "", barcode: "1", expirationDate: "01-Jan-2099", price: "95",
      category: "1", supplier: "", quantity: "100", name: "Item",
      minStock: "1", img: "", remove: "", ...overrides,
    };
    for (const [key, value] of Object.entries(fields)) form.append(key, value);
    if (image) form.append("imagename", new Blob(["x"], { type: image.type }), image.name);
    return call("POST", "inventory/product", { token, form });
  }

  async function stop() {
    server.closeAllConnections();
    await new Promise((resolve) => server.close(resolve));
    fs.rmSync(dataFolder, { recursive: true, force: true });
  }

  return { call, loginAsAdmin, addProduct, stop, dataFolder };
}

module.exports = { startApi };
