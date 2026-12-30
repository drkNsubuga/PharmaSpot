const { startApi } = require("./helpers/api");

let api, admin;
beforeAll(async () => {
  api = await startApi();
  admin = await api.loginAsAdmin();
});
afterAll(() => api.stop());

const login = (username, password) =>
  api.call("POST", "users/login", { body: { username, password } });
const addUser = (fields) =>
  api.call("POST", "users/post", {
    token: admin,
    body: { id: "", fullname: "Cashier", password: "cashier-1", ...fields },
  });

test.each([
  ["GET", "users/all"], ["GET", "users/user/1"], ["POST", "users/post"],
  ["DELETE", "users/user/1"], ["GET", "inventory/products"], ["POST", "inventory/product"],
  ["DELETE", "inventory/product/1"], ["GET", "customers/all"], ["POST", "customers/customer"],
  ["GET", "categories/all"], ["POST", "categories/category"], ["GET", "settings/get"],
  ["POST", "settings/post"], ["GET", "all"], ["GET", "on-hold"], ["POST", "new"],
  ["PUT", "new"], ["POST", "delete"],
])("%s %s needs a login", async (method, url) => {
  expect((await api.call(method, url)).status).toBe(401);
  expect((await api.call(method, url, { token: "wrong" })).status).toBe(401);
});

test("passwords never leave the server", async () => {
  const replies = [
    await login("admin", "s3cure-pass"),
    await api.call("GET", "users/all", { token: admin }),
    await api.call("GET", "users/user/1", { token: admin }),
    await addUser({ username: "leak-check" }),
  ];
  for (const { data } of replies) expect(JSON.stringify(data)).not.toMatch(/\$2[aby]\$/);
});

test("the default password must be changed before anything else works", async () => {
  jest.resetModules();
  const fresh = await startApi();
  await fresh.call("GET", "users/check");
  const { data } = await fresh.call("POST", "users/login", { body: { username: "admin", password: "admin" } });
  expect(data.must_change_password).toBe(true);
  expect((await fresh.call("GET", "users/all", { token: data.token })).status).toBe(403);
  for (const password of ["", "short", "admin"]) {
    const reply = await fresh.call("POST", "users/change-password", { token: data.token, body: { password } });
    expect(reply.status).toBe(400);
  }
  await fresh.call("POST", "users/change-password", { token: data.token, body: { password: "better-one" } });
  expect((await fresh.call("GET", "users/all", { token: data.token })).status).toBe(200);
  await fresh.stop();
});

test("a cashier without permissions is refused, and cannot promote themselves", async () => {
  await addUser({ username: "cashier" });
  const { data: me } = await login("cashier", "cashier-1");
  const token = me.token;
  for (const [method, url] of [
    ["POST", "inventory/product"], ["DELETE", "inventory/product/1"],
    ["POST", "categories/category"], ["POST", "settings/post"],
    ["GET", "all"], ["DELETE", "users/user/1"],
  ]) {
    expect((await api.call(method, url, { token })).status).toBe(403);
  }
  const edit = (body) => api.call("POST", "users/post", { token, body });
  expect((await edit({ id: "1", fullname: "x", username: "admin", password: "hijacked" })).status).toBe(403);
  await edit({ id: String(me._id), fullname: "Cash", username: "cashier", password: "", perm_users: "on" });
  const saved = (await api.call("GET", `users/user/${me._id}`, { token })).data;
  expect(saved).toMatchObject({ fullname: "Cash", perm_users: 0 });
});

test("editing a user with a blank password keeps the password", async () => {
  const { data: user } = await addUser({ username: "keeper", perm_products: "on" });
  await api.call("POST", "users/post", {
    token: admin, body: { id: String(user._id), fullname: "Keeper", username: "keeper", password: "" },
  });
  expect((await login("keeper", "")).data.auth).toBe(false);
  const { data } = await login("keeper", "cashier-1");
  expect(data).toMatchObject({ auth: true, perm_products: 0 });
});

test("logging out and deleting a user end the session", async () => {
  const { data: user } = await addUser({ username: "leaver" });
  const { data: session } = await login("leaver", "cashier-1");
  await api.call("DELETE", `users/user/${user._id}`, { token: admin });
  expect((await api.call("GET", "inventory/products", { token: session.token })).status).toBe(401);
  const second = (await login("admin", "s3cure-pass")).data.token;
  await api.call("GET", "users/logout/1", { token: second });
  expect((await api.call("GET", "inventory/products", { token: second })).status).toBe(401);
});

test("the administrator account cannot be deleted", async () => {
  expect((await api.call("DELETE", "users/user/1", { token: admin })).status).toBe(400);
});

test("two users cannot share a username", async () => {
  await addUser({ username: "twin" });
  expect((await addUser({ username: "twin" })).status).toBe(400);
});

test("removing a permission works at once, without a new login", async () => {
  const { data: user } = await addUser({ username: "demoted", perm_categories: "on" });
  const { token } = (await login("demoted", "cashier-1")).data;
  const add = () => api.call("POST", "categories/category", { token, body: { name: "x" } });
  expect((await add()).status).toBe(200);
  await api.call("POST", "users/post", {
    token: admin, body: { id: String(user._id), fullname: "Demoted", username: "demoted", password: "" },
  });
  expect((await add()).status).toBe(403);
});

test("a session ends after 12 idle hours", async () => {
  const { token } = (await login("admin", "s3cure-pass")).data;
  const later = Date.now() + 13 * 60 * 60 * 1000;
  const clock = jest.spyOn(Date, "now").mockReturnValue(later);
  const { status } = await api.call("GET", "inventory/products", { token });
  clock.mockRestore();
  expect(status).toBe(401);
});

test("password guessing is limited", async () => {
  let last;
  for (let i = 0; i < 25; i++) last = await login("admin", "wrong");
  expect(last.status).toBe(429);
});
