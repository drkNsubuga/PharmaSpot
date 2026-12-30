const { startApi } = require("./helpers/api");

let api, token;
beforeAll(async () => {
  api = await startApi();
  token = await api.loginAsAdmin();
});
afterAll(() => api.stop());

const get = async (url) => (await api.call("GET", url, { token })).data;
const send = (method, url, body) => api.call(method, url, { token, body });
const findProduct = async (skuCode) =>
  (await send("POST", "inventory/product/sku", { skuCode })).data;

describe("shop settings", () => {
  const save = (fields = {}, logo) => {
    const form = new FormData();
    const values = {
      id: "", img: "", remove: "", app: "Standalone Point of Sale", store: "Mama's & Sons",
      address_one: "Plot 1", address_two: "Kampala", contact: "0800", tax: "T1", symbol: "USh",
      percentage: "18", footer: "Thank you", ...fields,
    };
    for (const [key, value] of Object.entries(values)) form.append(key, value);
    if (logo) form.append("imagename", new Blob(["x"], { type: logo }), "logo");
    return api.call("POST", "settings/post", { token, form });
  };

  test("are saved on first run and can be changed later", async () => {
    expect((await save({ charge_tax: "on" })).status).toBe(200);
    expect((await get("settings/get")).settings).toMatchObject({
      store: "Mama&#x27;s &amp; Sons", symbol: "USh", percentage: "18", charge_tax: true, quick_billing: false,
    });
    expect((await save({ id: "1", store: "New name" })).status).toBe(200);
    expect((await get("settings/get")).settings).toMatchObject({ store: "New name", charge_tax: false });
  });

  test("keep the logo until it is removed, and refuse files that are not images", async () => {
    await save({ id: "1" }, "image/png");
    const { img } = (await get("settings/get")).settings;
    expect(img).toBe("logo.png");
    await save({ id: "1", img });
    expect((await get("settings/get")).settings.img).toBe(img);
    await save({ id: "1", img, remove: "1" });
    expect((await get("settings/get")).settings.img).toBe("");

    jest.spyOn(console, "error").mockImplementation(() => {});
    expect((await save({ id: "1" }, "text/html")).status).toBe(500);
  });
});

test("categories can be added, renamed and deleted", async () => {
  expect((await send("POST", "categories/category", { id: "", name: " Syrups " })).status).toBe(200);
  const [category] = await get("categories/all");
  expect(category.name).toBe("Syrups");
  await send("PUT", "categories/category", { id: String(category._id), name: "Tablets" });
  expect(await get("categories/all")).toEqual([{ _id: category._id, name: "Tablets" }]);
  await send("DELETE", `categories/category/${category._id}`);
  expect(await get("categories/all")).toEqual([]);
});

describe("products", () => {
  test("can be edited without creating a copy, and keep their picture", async () => {
    await api.addProduct(token, { barcode: "E1" }, { name: "a.png", type: "image/png" });
    const before = await findProduct("E1");
    await api.addProduct(token, { id: String(before._id), barcode: "E1", img: before.img, price: "120", quantity: "7" });
    const after = (await get("inventory/products")).filter((p) => p.barcode === "E1");
    expect(after).toHaveLength(1);
    expect(after[0]).toMatchObject({ _id: before._id, img: before.img, price: "120", quantity: "7" });
  });

  test("can be deleted", async () => {
    await api.addProduct(token, { barcode: "D1" });
    const { _id } = await findProduct("D1");
    expect((await send("DELETE", `inventory/product/${_id}`)).status).toBe(200);
    expect(await findProduct("D1")).toBeFalsy();
  });

  test("a sale still completes after one of its products was deleted", async () => {
    await api.addProduct(token, { barcode: "S1" });
    const kept = await findProduct("S1");
    const items = [{ id: 999, quantity: 1 }, { id: kept._id, quantity: 4 }];
    const sale = { _id: 50, items, total: "5", paid: "5", status: 1, ref_number: "", customer: 0, date: new Date().toJSON() };
    expect((await send("POST", "new", sale)).status).toBe(200);
    expect(Number((await findProduct("S1")).quantity)).toBe(96);
  });
});

test("customers can be deleted", async () => {
  await send("POST", "customers/customer", { _id: 5, name: "Jane" });
  expect((await send("DELETE", "customers/customer/5")).status).toBe(200);
  expect(await get("customers/all")).toEqual([]);
});

describe("open orders", () => {
  const order = (_id, fields) => ({
    _id, items: [{ id: 1, quantity: 1 }], total: "10", paid: "", status: 0,
    ref_number: "", customer: 0, date: "2026-05-05T10:00:00.000Z", user_id: 1, till: 1, ...fields,
  });
  const ids = async (url) => (await get(url)).map((o) => o._id).sort();

  test("are listed by reference or by customer", async () => {
    await send("POST", "new", order(101, { ref_number: "Table 1" }));
    await send("POST", "new", order(102, { customer: { id: 5, name: "Jane" } }));
    expect(await ids("on-hold")).toEqual([101]);
    expect(await ids("customer-orders")).toEqual([102]);
  });

  test("reports respect the dates, the cashier and the status", async () => {
    await send("POST", "new", order(201, { status: 1, paid: "10" }));
    await send("POST", "new", order(202, { status: 1, paid: "10", user_id: 2 }));
    await send("POST", "new", order(203, { status: 1, paid: "10", date: "2026-06-05T10:00:00.000Z" }));
    const may = "by-date?start=2026-05-01&end=2026-05-31&till=0&status=1";
    expect(await ids(`${may}&user=0`)).toEqual([201, 202]);
    expect(await ids(`${may}&user=2`)).toEqual([202]);
  });

  test("the same order number cannot be saved twice", async () => {
    jest.spyOn(console, "error").mockImplementation(() => {});
    expect((await send("POST", "new", order(201))).status).toBe(500);
    expect((await get("201")).status).toBe(1);
  });
});
