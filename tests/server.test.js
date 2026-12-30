const fs = require("fs");
const os = require("os");
const path = require("path");

const mockDataFolder = fs.mkdtempSync(path.join(os.tmpdir(), "pharmaspot-server-"));

jest.mock("electron", () => ({ app: { getPath: () => mockDataFolder } }));
jest.mock("electron-store", () =>
  jest.fn().mockImplementation(() => ({ get: () => undefined })),
);

const http = require("http");

let server;
let base;

beforeAll(async () => {
  process.env.PORT = "0";
  jest.spyOn(console, "log").mockImplementation(() => {});
  const createServer = http.createServer;
  jest.spyOn(http, "createServer").mockImplementation((...args) => {
    server = createServer(...args);
    return server;
  });
  require("../server");
  if (!server.listening) await new Promise((resolve) => server.once("listening", resolve));
  base = `http://127.0.0.1:${server.address().port}`;
});

afterAll(async () => {
  server.closeAllConnections();
  await new Promise((resolve) => server.close(resolve));
  fs.rmSync(mockDataFolder, { recursive: true, force: true });
});

test("the real server starts and answers", async () => {
  const response = await fetch(base);
  expect(response.status).toBe(200);
  expect(await response.text()).toBe("POS Server Online.");
});

test("browser preflight requests are answered without a login", async () => {
  const response = await fetch(`${base}/api/inventory/products`, { method: "OPTIONS" });
  expect(response.status).toBe(200);
  expect(response.headers.get("access-control-allow-headers")).toContain("X-Access-Token");
});

test("other requests still need a login", async () => {
  const response = await fetch(`${base}/api/inventory/products`);
  expect(response.status).toBe(401);
});

// Also makes sure every database has loaded before the folder is deleted.
test("a logged-in user can reach every part of the API", async () => {
  const post = (url, body, token = "") =>
    fetch(`${base}/api/${url}`, {
      method: "POST",
      headers: { "Content-Type": "application/json", "X-Access-Token": token },
      body: JSON.stringify(body),
    });
  await fetch(`${base}/api/users/check`);
  const login = await post("users/login", { username: "admin", password: "admin" });
  const { token } = await login.json();
  await post("users/change-password", { password: "s3cure-pass" }, token);

  for (const url of [
    "inventory/products", "categories/all", "customers/all", "settings/get", "users/all", "all",
  ]) {
    const response = await fetch(`${base}/api/${url}`, { headers: { "X-Access-Token": token } });
    expect([url, response.status]).toEqual([url, 200]);
  }
});

test("only this computer can connect by default", () => {
  expect(server.address().address).toBe("127.0.0.1");
});
