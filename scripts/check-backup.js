/** Round-trip check for backup and restore. Run with: npm run test:backup */
const assert = require("assert");
const fs = require("fs");
const Module = require("module");
const os = require("os");
const path = require("path");

const root = fs.mkdtempSync(path.join(os.tmpdir(), "pharmaspot-backup-"));
process.env.APPDATA = root;
process.env.APPNAME = "PharmaSpot";

const load = Module._load;
Module._load = function (name, ...rest) {
  if (name === "electron") {
    return { app: { getVersion: () => "0", getName: () => "" }, dialog: {}, shell: {} };
  }
  return load.call(this, name, ...rest);
};
const { createBackup, restoreBackup } = require("../assets/js/native_menu/menuController");

(async () => {
  const [db, uploads, zip] = ["db", "uploads", "backup.zip"].map((n) => path.join(root, n));
  fs.mkdirSync(db);
  fs.mkdirSync(uploads);
  fs.writeFileSync(path.join(db, "users.db"), '{"_id":1}\n');
  fs.writeFileSync(path.join(uploads, "logo.png"), Buffer.from([1, 2, 3]));

  await createBackup(db, uploads, zip);
  fs.writeFileSync(path.join(db, "users.db"), "damaged");
  fs.rmSync(path.join(uploads, "logo.png"));
  await restoreBackup(zip, db, uploads);

  assert.equal(fs.readFileSync(path.join(db, "users.db"), "utf8"), '{"_id":1}\n');
  assert.deepEqual([...fs.readFileSync(path.join(uploads, "logo.png"))], [1, 2, 3]);
  console.log("Backup and restore work");
})()
  .catch((err) => {
    console.error(err);
    process.exitCode = 1;
  })
  .finally(() => fs.rmSync(root, { recursive: true, force: true }));
