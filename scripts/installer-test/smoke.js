// Drives an installed PharmaSpot the way a cashier would.
// node scripts/installer-test/smoke.js <full|server|client|seed|upgraded> <path to app>
const { spawn } = require("child_process");
const fs = require("fs"), os = require("os"), path = require("path");
const [mode, exe] = process.argv.slice(2);
const OUT = path.resolve("smoke-out"); fs.mkdirSync(OUT, { recursive: true });
const CDP = 9222, INSPECT = 9229, PASS = mode === "client" ? "till-pass-2" : "s3cure-pass";
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
let app, page, main, shots = 0; const errors = [];
const ok = (m) => console.log("  PASS", m);
const assert = (c, m) => { if (!c) throw new Error("FAILED: " + m); ok(m); };

class Session {
  static async open(url) {
    const s = new Session(); s.id = 0; s.wait = new Map(); s.ws = new WebSocket(url);
    await new Promise((r, j) => { s.ws.onopen = r; s.ws.onerror = () => j(new Error("ws " + url)); });
    s.ws.onmessage = (e) => { const m = JSON.parse(e.data);
      const done = s.wait.get(m.id); s.wait.delete(m.id); if (typeof done === "function") done(m);
      if (m.method === "Runtime.exceptionThrown") errors.push((m.params.exceptionDetails.exception?.description || m.params.exceptionDetails.text).slice(0, 400)); };
    return s;
  }
  send(method, params = {}) { return new Promise((r, j) => { const id = ++this.id;
    const t = setTimeout(() => j(new Error("timeout " + method)), 15000);
    this.wait.set(id, (m) => { clearTimeout(t); m.error ? j(new Error(m.error.message)) : r(m.result); });
    this.ws.send(JSON.stringify({ id, method, params })); }); }
  async eval(expression, extra = {}) {
    const r = await this.send("Runtime.evaluate", { expression, returnByValue: true, awaitPromise: true, userGesture: true, ...extra });
    if (r.exceptionDetails) throw new Error(r.exceptionDetails.exception?.description || r.exceptionDetails.text);
    return r.result.value; }
}
const json = async (u) => (await fetch(u, { signal: AbortSignal.timeout(3000) })).json();
async function until(what, fn, ms = 40000) { const end = Date.now() + ms; let last;
  while (Date.now() < end) { try { const v = await fn(); if (v) return v; last = v; } catch (e) { last = e.message; } await sleep(250); }
  throw new Error(`FAILED: waited for ${what} (last: ${JSON.stringify(last)})`); }
const see = (what, js, ms) => until(what, () => page.eval(js), ms).then((v) => { ok(what); return v; });
// Writes a value into code that runs inside the app, with nothing left that could end the script early.
const js = (value) => JSON.stringify(value).replace(/[<>\/\u2028\u2029]/g, (c) => "\\u" + c.charCodeAt(0).toString(16).padStart(4, "0"));
const visible = (s) => `(()=>{const e=document.querySelector(${js(s)});return !!e&&e.getClientRects().length>0})()`;
const fill = (s, v) => page.eval(`(()=>{const e=document.querySelector(${js(s)});e.value=${js(v)};e.dispatchEvent(new Event("input",{bubbles:true}));e.dispatchEvent(new Event("change",{bubbles:true}))})()`);
const click = (s) => page.eval(`document.querySelector(${js(s)}).click()`);
const submit = (s) => page.eval(`document.querySelector(${js(s)}).requestSubmit()`);
async function shot(name) { try { const r = await page.send("Page.captureScreenshot", { format: "jpeg", quality: 70 });
  fs.writeFileSync(path.join(OUT, `${mode}-${String(++shots).padStart(2, "0")}-${name}.jpg`), Buffer.from(r.data, "base64")); } catch (e) { console.log("  (no screenshot)", e.message); } }

async function launch() {
  const extra = (process.env.APP_ARGS || "").split(" ").filter(Boolean);
  const log = fs.openSync(path.join(OUT, `${mode}-app.log`), "a");
  app = spawn(exe, [`--inspect=${INSPECT}`, `--remote-debugging-port=${CDP}`, ...extra], { stdio: ["ignore", log, log] });
  app.on("exit", (c, s) => console.log("  app exited", c, s)); app.on("error", (e) => console.log("  app error", e.message));
  const target = await until("the app window", async () => (await json(`http://127.0.0.1:${CDP}/json`)).find((t) => t.type === "page" && t.url.includes("index.html")), 60000);
  page = await Session.open(target.webSocketDebuggerUrl); await page.send("Runtime.enable"); await page.send("Page.enable");
  if (mode !== "seed") main = await Session.open((await json(`http://127.0.0.1:${INSPECT}/json`))[0].webSocketDebuggerUrl);
  ok("app window opened");
}
const inMain = (body) => main.eval(`(async()=>{const electron=process.mainModule.require("electron");${body}})()`);
async function quit() { const gone = new Promise((r) => app.once("exit", r));
  await inMain("setTimeout(()=>electron.app.quit(),1000)"); main.ws.close(); page.ws.close();
  if (await Promise.race([gone.then(() => 1), sleep(15000)]) !== 1) { app.kill("SIGKILL"); throw new Error("FAILED: app did not close"); } ok("app closes normally"); await sleep(1500); }

async function login(password, first) {
  await see("login screen", visible("#account"));
  await fill('#account [name=username]', "admin"); await fill('#account [name=password]', first ? "admin" : password);
  await submit("#account");
  if (first) { await see("must replace the default password", visible("#new_password_form")); await shot("new-password");
    await fill("#new_password", password); await fill("#new_password_repeat", password); await submit("#new_password_form"); }
  await see("logged in", visible("#main_app") + '&&document.querySelector("#loggedin-user").textContent.length>0');
}
async function shopSettings(type) {
  await see("settings asked on first run", visible("#settingsModal"));
  await page.eval(`(()=>{const a=document.querySelector("#app");a.value=${js(type)};a.dispatchEvent(new Event("change",{bubbles:true}))})()`);
  await sleep(800); await page.eval("window.__old=1");
  for (const [k, v] of Object.entries({ store: "Test Pharmacy", address_one: "Plot 1", address_two: "Kampala", symbol: "USh", percentage: "0", footer: "Thank you" })) await fill("#settings_form #" + k, v);
  await click("#settings_form #save_settings");
  await see("settings saved", '!window.__old&&document.title.includes("Test Pharmacy")');
}
const count = (n) => see(`stock shows ${n}`, `[...document.querySelectorAll("#parent .box .count")].some(e=>e.textContent==="${n}")`);
async function addProduct() {
  await click("#newProductModal"); await see("product form", visible("#newProduct"));
  for (const [k, v] of Object.entries({ productName: "Paracetamol 500mg", barcode: "0012345ABC", product_price: "95", quantity: "10", minStock: "1", expirationDate: "31-Dec-2035" })) await fill("#saveProduct #" + k, v);
  await click("#submitProduct"); await see("product saved", visible("#NXConfirmButtonCancel")); await click("#NXConfirmButtonCancel");
  await see("product form closed", "!" + visible("#newProduct")); await count(10);
}
async function sell(code, left, label) {
  await fill("#skuCode", code); await submit("#searchBarCode");
  await see("scanned item is in the cart", 'document.querySelector("#payablePrice").value!==""&&parseFloat(document.querySelector("#payablePrice").value)===95');
  await click("#payButton"); await see("payment screen", visible("#paymentModel"));
  for (const k of ["1", "0", "0"]) await click(`#paymentModel .keypad-btn[data-val="${k}"]`);
  await see("change is 5", visible("#confirmPayment") + '&&parseFloat(document.querySelector("#change").textContent)===5'); await sleep(400); await shot(label + "-payment");
  await click("#confirmPayment"); await see("receipt shown", visible("#orderModal") + '&&document.querySelector("#viewTransaction").textContent.includes("Paracetamol")');
  assert(await page.eval('typeof printJS==="function"'), "receipt printing is available"); await sleep(500); await shot(label + "-receipt"); await count(left);
  await page.eval("location.reload()"); await sleep(1500); await see("ready for the next customer", visible("#main_app")); await count(left);
}
const lan = () => Object.values(os.networkInterfaces()).flat().find((i) => i.family === "IPv4" && !i.internal)?.address;
const reachable = async (h) => { try { return (await fetch(`http://${h}:3210/`, { signal: AbortSignal.timeout(3000) })).status === 200; } catch { return false; } };

async function backupAndRestore() {
  const file = path.join(OUT, "backup.zip").replace(/\\/g, "/");
  await inMain(`const d=electron.dialog;globalThis.__log=[];d.showSaveDialog=async()=>({canceled:false,filePath:${js(file)}});d.showOpenDialog=async()=>({canceled:false,filePaths:[${js(file)}]});
    d.showMessageBox=async(...a)=>{__log.push(a.at(-1).title);return{response:0}};d.showErrorBox=(t,m)=>{__log.push("ERROR "+t+": "+m)};`);
  const menu = (l) => inMain(`electron.Menu.getApplicationMenu().items.find(i=>i.label==="File").submenu.items.find(i=>i.label===${js(l)}).click()`);
  const said = (t) => until(t, async () => { const l = await main.eval("globalThis.__log"); const e = l.find((x) => x.startsWith("ERROR")); if (e) { console.log("  " + e); process.exitCode = 1; } return l.includes(t); }).then(() => ok(t));
  await menu("Backup"); await said("Backup Successful"); assert(fs.statSync(file).size > 500, "backup file written");
  await sell("0012345ABC", 8, "after-backup");
  await menu("Restore"); await said("Restore Successful");
  await login(PASS); await count(9); ok("restore brought back the earlier stock"); await shot("restored");
}

const modes = {
  async full() {
    await launch(); await login(PASS, true); await shopSettings("Standalone Point of Sale"); await addProduct(); await shot("product");
    await sell("0012345ABC", 9, "sale"); await backupAndRestore();
    assert(await reachable("127.0.0.1"), "server answers on this computer"); const ip = lan(); if (ip) assert(!(await reachable(ip)), "other computers cannot connect");
    assert((await fetch("http://127.0.0.1:3210/api/users/all")).status === 401, "API refuses requests without a login");
    await quit(); await launch(); await login(PASS); await count(9); ok("data is still there after restarting the app"); await quit();
  },
  async server() {
    await launch(); await login(PASS, true); await shopSettings("Network Point of Sale Server"); await addProduct(); await sell("0012345ABC", 9, "sale");
    await until("server on the network address", () => reachable(process.env.SERVER_IP)); ok("server reachable on " + process.env.SERVER_IP);
    fs.writeFileSync(path.join(OUT, "server-ready"), ""); await until("the till's sale", () => fs.existsSync(path.join(OUT, "client-done")), 180000);
    await page.eval("location.reload()"); await sleep(1500); await count(8); ok("server sees the till's sale"); await shot("after-till-sale"); await quit();
  },
  async client() {
    await launch(); await login(PASS, true); await see("settings asked on first run", visible("#settingsModal"));
    await page.eval('(()=>{const a=document.querySelector("#app");a.value="Network Point of Sale Terminal";a.dispatchEvent(new Event("change",{bubbles:true}))})()');
    await see("network form", visible("#net_settings_form")); await see("hardware number filled in", 'document.querySelector("#mac").value.length>5');
    await fill("#ip", process.env.SERVER_IP); await fill("#till", "2"); await shot("network-form"); await page.eval("window.__old=1");
    await click("#net_settings_form #save_settings"); await until("reload", () => page.eval("!window.__old"));
    await login("s3cure-pass"); await count(9); ok("till shows the server's stock"); await sell("0012345ABC", 8, "till-sale");
    fs.writeFileSync(path.join(OUT, "client-done"), "");
    await until("the server to close", async () => !(await reachable(process.env.SERVER_IP)), 90000);
    await fill("#skuCode", "0012345ABC"); await submit("#searchBarCode");
    await see("a lost server is reported when scanning", 'document.body.textContent.includes("shop server is not responding")'); await shot("server-lost"); await quit();
  },
  async seed() {
    await launch(); await until("old server", () => reachable("127.0.0.1")); await sleep(3000);
    const post = async (u, f) => { const b = new FormData(); for (const k in f) b.append(k, f[k]); const r = await fetch("http://127.0.0.1:3210/api/" + u, { method: "POST", body: b }); assert(r.status === 200, "1.5.3 " + u); };
    await post("settings/post", { id: "", img: "", remove: "", app: "Standalone Point of Sale", store: "Test Pharmacy", address_one: "Plot 1", address_two: "Kampala", contact: "", tax: "", symbol: "USh", percentage: "0", footer: "x" });
    await post("inventory/product", { id: "", img: "", remove: "", category: "0", supplier: "", name: "Paracetamol 500mg", barcode: "8901234", price: "95", expirationDate: "31-Dec-2035", quantity: "10", minStock: "1" });
    await sleep(1000); await shot("old-version"); app.kill(); await sleep(3000);
  },
  async upgraded() {
    await launch(); assert((await inMain("return electron.app.getVersion()")) === require("../../package.json").version, "the new version is running");
    await login(PASS, true); await count(10); ok("1.5.3 stock kept"); await see("1.5.3 settings kept", 'document.title.includes("Test Pharmacy")'); await sell("8901234", 9, "upgraded-sale"); await quit();
  },
};
const hard = setTimeout(() => { console.log("FAILED: whole test took too long"); app?.kill("SIGKILL"); process.exit(1); }, 330000); hard.unref();
modes[mode]().then(() => console.log("ALL PASSED", mode), async (e) => { console.log(e.message); process.exitCode = 1;
  if (page) { await shot("failure"); console.log("  dialog:", await page.eval('[...document.querySelectorAll("[id^=NotiflixReport],[id^=NotiflixConfirm]")].map(e=>e.textContent).join("|")').catch(() => "?")); } })
  .finally(() => { console.log("page errors:", errors.length ? [...new Set(errors)].join("\n") : "none"); app?.kill("SIGKILL"); setTimeout(() => process.exit(), 500); });
