/** Round-trip check for backup and restore. Run with: npm run test:backup */
const assert = require("assert");
const crypto = require("crypto");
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
const { ZipArchive } = require("archiver");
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

  // Damaged or hostile backups must be refused before anything is overwritten.
  const pack = (file, entries) => new Promise((resolve, reject) => {
    const archive = new ZipArchive({ store: true });
    archive.on("error", reject);
    archive.pipe(fs.createWriteStream(file).on("close", resolve));
    for (const [name, content] of Object.entries(entries)) archive.append(content, { name });
    archive.finalize();
  });
  const sha = (data) => crypto.createHash("sha256").update(data).digest("hex");
  const bad = path.join(root, "bad.zip");
  const inner = path.join(root, "inner.zip");
  const unchanged = () => assert.equal(fs.readFileSync(path.join(db, "users.db"), "utf8"), '{"_id":1}\n');

  await pack(inner, { "databases/users.db": "changed" });
  await pack(bad, { "backup.zip": fs.readFileSync(inner), "sha256.txt": sha("something else") });
  await assert.rejects(restoreBackup(bad, db, uploads), /integrity/);
  await pack(bad, { "holiday.txt": "not a backup" });
  await assert.rejects(restoreBackup(bad, db, uploads), /SHA256 file not found/);

  await pack(inner, { "databases/xx/xx/evil.txt": "x" });
  const escaping = Buffer.from(fs.readFileSync(inner).toString("latin1").replaceAll("xx/xx", "../.."), "latin1");
  await pack(bad, { "backup.zip": escaping, "sha256.txt": sha(escaping) });
  await assert.rejects(restoreBackup(bad, db, uploads), /directory traversal/);
  unchanged();
  assert.ok(!fs.existsSync(path.join(path.dirname(root), "evil.txt")));
  console.log("Backup and restore work, and bad backups are refused");
})()
  .catch((err) => {
    console.error(err);
    process.exitCode = 1;
  })
  .finally(() => fs.rmSync(root, { recursive: true, force: true }));
