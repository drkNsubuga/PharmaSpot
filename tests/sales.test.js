const { startApi } = require("./helpers/api");

let api, token, product, nextId = 1000;
beforeAll(async () => {
  api = await startApi();
  token = await api.loginAsAdmin();
});
afterAll(() => api.stop());

beforeEach(async () => {
  const barcode = `P${nextId}`;
  await api.addProduct(token, { barcode });
  product = (await api.call("POST", "inventory/product/sku", { token, body: { skuCode: barcode } })).data;
});

const stock = async () =>
  Number((await api.call("GET", `inventory/product/${product._id}`, { token })).data.quantity);
const sale = (fields = {}) => ({
  _id: nextId++, items: [{ id: product._id, quantity: 10 }], total: "95.00",
  paid: "95.00", status: 1, ref_number: "", customer: 0,
  date: new Date().toJSON(), user_id: 1, till: 1, ...fields,
});
const save = (body, method = "POST") => api.call(method, "new", { token, body });

describe("stock after a sale", () => {
  test("goes down when the exact amount is paid", async () => {
    await save(sale());
    expect(await stock()).toBe(90);
  });

  test("goes down when the customer pays more and takes change", async () => {
    await save(sale({ paid: "100.00" }));
    expect(await stock()).toBe(90);
  });

  test("goes down for totals above one million", async () => {
    await save(sale({ total: "1250000.00", paid: "2000000.00" }));
    expect(await stock()).toBe(90);
  });

  test("is unchanged while an order is on hold, and goes down once when it is paid", async () => {
    const held = sale({ status: 0, paid: "", ref_number: "A" });
    await save(held);
    expect(await stock()).toBe(100);
    const paid = { ...held, status: 1, paid: "100.00" };
    expect((await save(paid, "PUT")).status).toBe(200);
    expect((await save(paid, "PUT")).status).toBe(409);
    expect(await stock()).toBe(90);
  });

  test("is unchanged when the customer has not paid enough", async () => {
    await save(sale({ paid: "50.00" }));
    expect(await stock()).toBe(100);
  });

  test("is correct when many tills sell at once", async () => {
    await Promise.all(Array.from({ length: 9 }, () => save(sale())));
    expect(await stock()).toBe(10);
  });
});

describe("completed sales", () => {
  test("cannot be overwritten or deleted", async () => {
    const done = sale();
    await save(done);
    expect((await save({ ...done, total: "1.00" }, "PUT")).status).toBe(409);
    expect((await api.call("POST", "delete", { token, body: { orderId: done._id } })).status).toBe(409);
    expect((await api.call("GET", String(done._id), { token })).data.total).toBe("95.00");
  });

  test("held orders can be deleted", async () => {
    const held = sale({ status: 0, paid: "", ref_number: "B" });
    await save(held);
    expect((await api.call("POST", "delete", { token, body: { orderId: held._id } })).status).toBe(200);
  });

  test("invalid orders are refused", async () => {
    expect((await save(sale({ items: [{ id: 1, quantity: -5 }] }))).status).toBe(400);
  });

  test("reports find tills saved as text or number", async () => {
    await save(sale({ till: "7" }));
    await save(sale({ till: 7 }));
    const { data } = await api.call("GET", "by-date?start=2020-01-01&end=2099-01-01&user=0&status=1&till=7", { token });
    expect(data).toHaveLength(2);
  });
});

describe("catalogue", () => {
  const find = async (skuCode) =>
    (await api.call("POST", "inventory/product/sku", { token, body: { skuCode } })).data;

  test("keeps leading zeros and letters in barcodes", async () => {
    await api.addProduct(token, { barcode: "0123456789012" });
    await api.addProduct(token, { barcode: "ABC-01" });
    expect((await find("0123456789012")).barcode).toBe("0123456789012");
    expect((await find("ABC-01")).barcode).toBe("ABC-01");
  });

  test("accepts images and refuses other files", async () => {
    expect((await api.addProduct(token, {}, { name: "a.html", type: "image/png" })).status).toBe(200);
    const products = (await api.call("GET", "inventory/products", { token })).data;
    expect(products.find((p) => p.img).img).toMatch(/^\d+\.png$/);
    expect((await api.addProduct(token, {}, { name: "a.html", type: "text/html" })).status).toBe(500);
  });

  test("customers can be edited", async () => {
    await api.call("POST", "customers/customer", { token, body: { _id: 1700000000, name: "Jane" } });
    await api.call("PUT", "customers/customer", { token, body: { _id: 1700000000, name: "Janet" } });
    const { data } = await api.call("GET", "customers/customer/1700000000", { token });
    expect(data).toMatchObject({ _id: 1700000000, name: "Janet" });
  });
});
