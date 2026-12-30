const fs = require("fs");
const os = require("os");
const path = require("path");

const folder = fs.mkdtempSync(path.join(os.tmpdir(), "pharmaspot-backup-"));
process.env.APPDATA = folder;
process.env.APPNAME = "PharmaSpot";

jest.mock("electron", () => ({
  app: { getVersion: () => "1.6.0", getName: () => "PharmaSpot" },
  dialog: { showMessageBox: jest.fn(async () => ({ response: 0 })), showErrorBox: jest.fn() },
  shell: { openExternal: jest.fn() },
}), { virtual: true });
// archiver 8 is an ES module, which Jest cannot load without extra flags.
jest.mock("archiver", () => ({ ZipArchive: class {} }));

const { dialog, shell } = require("electron");
const { isNewer, checkForUpdates } = require("../assets/js/native_menu/menuController");

afterAll(() => fs.rmSync(folder, { recursive: true, force: true }));

test("versions are compared as numbers", () => {
  expect(isNewer("v1.10.0", "1.9.2")).toBe(true);
  expect(isNewer("v1.6.0", "1.6.0")).toBe(false);
  expect(isNewer("v1.5.9", "1.6.0")).toBe(false);
});

test("a new release opens the download page, and a silent check stays quiet otherwise", async () => {
  global.fetch = jest.fn(async () => ({ ok: true, json: async () => ({ tag_name: "v1.6.0" }) }));
  await checkForUpdates({ silent: true });
  expect(dialog.showMessageBox).not.toHaveBeenCalled();

  global.fetch = jest.fn(async () => ({ ok: true, json: async () => ({ tag_name: "v1.6.1" }) }));
  await checkForUpdates({ silent: true });
  expect(shell.openExternal).toHaveBeenCalledWith(expect.stringContaining("/releases/latest"));

  global.fetch = jest.fn(async () => { throw new Error("offline"); });
  jest.spyOn(console, "error").mockImplementation(() => {});
  await checkForUpdates({ silent: true });
  expect(dialog.showErrorBox).not.toHaveBeenCalled();
});
