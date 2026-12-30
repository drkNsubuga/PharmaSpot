const { app, dialog, shell } = require("electron");
let mainWindow;
const path = require("path");
const iconPath = path.join(__dirname, "../../../assets/images/favicon.png");
const appVersion = app.getVersion();
const appName = app.getName();
const pkg = require("../../../package.json");
const { appConfig } = require("../../../app.config");
const unzipper = require('unzipper');
const { ZipArchive } = require('archiver');
const dbFolderPath = path.join(
  process.env.APPDATA,
  process.env.APPNAME,
  "server",
  "databases"
);
const uploadsFolderPath = path.join(
  process.env.APPDATA,
  process.env.APPNAME,
  "uploads"
);
const fs = require('fs');
const crypto = require('crypto');
const { pipeline } = require('stream/promises');

function showAbout() {
  const options = {
    applicationName: `${appName}`,
    applicationVersion: `v${appVersion}`,
    copyright: `Copyright © ${
      appConfig.COPYRIGHT_YEAR
    }-${new Date().getFullYear()} ${pkg.author}`,
    version: `v${appVersion}`,
    authors: [pkg.author],
    website: pkg.website,
    iconPath: iconPath,
  };
  app.setAboutPanelOptions(options);
  app.showAboutPanel();
}

function getDocs() {}

function sendFeedback() {}

/** True when version a is newer than version b, for example 1.10.0 and 1.9.2. */
function isNewer(a, b) {
  const parts = (version) =>
    version.replace(/^v/, "").split(".").map((n) => parseInt(n) || 0);
  const [x, y] = [parts(a), parts(b)];
  for (let i = 0; i < 3; i++) {
    if ((x[i] || 0) !== (y[i] || 0)) return (x[i] || 0) > (y[i] || 0);
  }
  return false;
}

/**
 * Looks for a newer published release and offers to open its download page.
 * @param {Object} [options]
 * @param {boolean} [options.silent] - only speak up when there is an update.
 */
async function checkForUpdates({ silent = false } = {}) {
  try {
    const response = await fetch(appConfig.RELEASE_API, {
      headers: { Accept: "application/vnd.github+json" },
      signal: AbortSignal.timeout(15000),
    });
    if (!response.ok) throw new Error(`Update server replied ${response.status}`);
    const release = await response.json();

    if (isNewer(release.tag_name, appVersion)) {
      const { response: choice } = await dialog.showMessageBox({
        type: "info",
        title: "New version available",
        message: `PharmaSpot ${release.tag_name} is available. You have v${appVersion}.`,
        detail:
          "Updates include security fixes. Save a backup from the File menu before installing.",
        buttons: ["Open download page", "Later"],
        cancelId: 1,
      });
      if (choice === 0) shell.openExternal(appConfig.RELEASE_PAGE);
    } else if (!silent) {
      dialog.showMessageBox({
        type: "info",
        title: "No updates available",
        message: `You are using the latest version: v${appVersion}`,
      });
    }
  } catch (err) {
    console.error("Update check failed:", err);
    if (!silent) {
      dialog.showErrorBox(
        "Update check failed",
        "Could not check for updates. Please check your internet connection.",
      );
    }
  }
}

/**
 * Backs up all database files in the dbFolderPath folder and the uploads folder to a zip archive at a custom location.
 * Stores the SHA256 hash as a file inside the zip (sha256.txt).
 * @param {string} dbFolderPath - Path to the folder containing all NeDB databases.
 * @param {string} uploadsFolderPath - Path to the uploads folder.
 * @param {string} backupZipPath - Path to save the backup zip file.
 * @returns {Promise<void>}
 */
const createBackup = async (dbFolderPath, uploadsFolderPath, backupZipPath) => {
  return new Promise((resolve, reject) => {
    const archive = new ZipArchive({ zlib: { level: 9 } });
    const output = fs.createWriteStream(backupZipPath);

    output.on('close', async () => {
      // Calculate hash of the zip file
      try {
        const hash = crypto.createHash('sha256');
        const input = fs.createReadStream(backupZipPath);
        input.on('data', chunk => hash.update(chunk));
        input.on('end', async () => {
          const digest = hash.digest('hex');
          // Add sha256.txt to the zip
          const tempZipPath = backupZipPath + '.tmp';
          const tempArchive = new ZipArchive({ zlib: { level: 9 } });
          const tempOutput = fs.createWriteStream(tempZipPath);

          tempOutput.on('close', () => {
            // Replace original zip with new zip containing sha256.txt
            fs.renameSync(tempZipPath, backupZipPath);
            resolve();
          });

          tempArchive.on('error', reject);

          tempArchive.pipe(tempOutput);
          tempArchive.append(fs.createReadStream(backupZipPath), { name: 'backup.zip' });
          tempArchive.append(digest, { name: 'sha256.txt' });
          tempArchive.finalize();
        });
      } catch (err) {
        reject(err);
      }
    });

    archive.on('error', reject);

    archive.pipe(output);
    archive.directory(dbFolderPath, 'databases');
    archive.directory(uploadsFolderPath, 'uploads');
    archive.finalize();
  });
}

/**
 * Restores the database and uploads folder from a zip archive to the specified folders.
 * Verifies the SHA256 hash from sha256.txt inside the zip before restoring.
 * @param {string} backupZipPath - Path to the backup zip file.
 * @param {string} dbFolderPath - Path to restore the NeDB data folder.
 * @param {string} uploadsFolderPath - Path to restore the uploads folder.
 * @returns {Promise<void>}
 */
const restoreBackup = async (backupZipPath, dbFolderPath, uploadsFolderPath) => {
  // Read sha256.txt from the zip
  const zip = await unzipper.Open.file(backupZipPath);
  const shaFileEntry = zip.files.find(f => f.path === 'sha256.txt');
  if (!shaFileEntry) throw new Error('SHA256 file not found in backup!');
  const expectedHash = (await shaFileEntry.buffer()).toString().trim();

  // Find backup.zip entry (the actual backup data)
  const backupEntry = zip.files.find(f => f.path === 'backup.zip');
  if (!backupEntry) throw new Error('backup.zip not found in backup!');

  // Calculate hash of backup.zip only (not the whole archive)
  const hash = crypto.createHash('sha256');
  await new Promise((resolve, reject) => {
    const stream = backupEntry.stream();
    stream.on('data', chunk => hash.update(chunk));
    stream.on('end', () => {
      const digest = hash.digest('hex');
      if (digest !== expectedHash) {
        reject(new Error('Backup file integrity check failed!'));
      } else {
        resolve();
      }
    });
    stream.on('error', reject);
  });

  // Restore directly from backup.zip stream, and wait until every file is written
  const targets = { databases: dbFolderPath, uploads: uploadsFolderPath };
  const entries = backupEntry.stream().pipe(unzipper.Parse({ forceStream: true }));
  for await (const entry of entries) {
    const [folder, ...rest] = entry.path.split('/');
    const base = targets[folder] && path.resolve(targets[folder]);
    if (!base || entry.type === 'Directory' || !rest.join('')) {
      entry.autodrain();
      continue;
    }

    // Prevent directory traversal
    const resolvedPath = path.resolve(base, ...rest);
    if (!resolvedPath.startsWith(base + path.sep)) {
      throw new Error('Security violation: Attempted directory traversal in backup!');
    }

    fs.mkdirSync(path.dirname(resolvedPath), { recursive: true });
    await pipeline(entry, fs.createWriteStream(resolvedPath));
  }
}

/**
 * Opens a dialog for the user to select a folder and saves the backup zip there.
 * Adds a timestamp to the backup file name.
 * @param {string} dbFolderPath - Path to the NeDB data folder.
 * @param {string} uploadsFolderPath - Path to the uploads folder.
 */
const saveBackupDialog = async (dbFolderPath, uploadsFolderPath) => {
  // Simple timestamp: YYYYMMDD-HHmmss
  const now = new Date();
  const timestamp = `${now.getFullYear()}${String(now.getMonth() + 1).padStart(2, '0')}${String(now.getDate()).padStart(2, '0')}-${String(now.getHours()).padStart(2, '0')}${String(now.getMinutes()).padStart(2, '0')}${String(now.getSeconds()).padStart(2, '0')}`;
  const defaultName = `${process.env.APPNAME}-backup-${timestamp}.zip`;
  const { canceled, filePath } = await dialog.showSaveDialog({
    title: "Save Database Backup",
    defaultPath: defaultName,
    filters: [{ name: "Zip Files", extensions: ["zip"] }]
  });

  if (!canceled && filePath) {
    try {
      await createBackup(dbFolderPath, uploadsFolderPath, filePath);
      dialog.showMessageBox({
        type: "info",
        title: "Backup Successful",
        message: "Backup saved successfully.",
        detail: `${filePath}`
      });
    } catch (err) {
      dialog.showErrorBox("Backup Failed", err.message || String(err));
    }
  }
};

/**
 * Opens a dialog for the user to select a backup zip file and restores the database and uploads folder.
 * @param {string} dbFolderPath - Path to restore the NeDB data folder.
 * @param {string} uploadsFolderPath - Path to restore the uploads folder.
 */
const restoreBackupDialog = async (dbFolderPath, uploadsFolderPath) => {
  const { canceled, filePaths } = await dialog.showOpenDialog({
    title: "Select Database Backup to Restore",
    filters: [{ name: "Zip Files", extensions: ["zip"] }],
    properties: ["openFile"]
  });

  if (!canceled && filePaths && filePaths[0]) {
    const confirm = await dialog.showMessageBox({
      type: "warning",
      title: "Confirm Restore",
      message: "Restoring a backup will overwrite your current database and uploads. Are you sure?",
      buttons: ["Restore", "Cancel"],
      defaultId: 1,
      cancelId: 1
    });
    if (confirm.response !== 0) return;

    try {
      // Keep the current data, in case the wrong backup was chosen
      const safetyFolder = path.join(path.dirname(uploadsFolderPath), "before-restore");
      fs.mkdirSync(safetyFolder, { recursive: true });
      const safetyCopy = path.join(safetyFolder, `before-restore-${Date.now()}.zip`);
      await createBackup(dbFolderPath, uploadsFolderPath, safetyCopy);
      await restoreBackup(filePaths[0], dbFolderPath, uploadsFolderPath);
      dialog.showMessageBox({
        type: "info",
        title: "Restore Successful",
        message: "Backup restored successfully.",
        detail: `Your previous data was saved to ${safetyCopy}`
      });
      // Looked up here because a restart replaces the server module
      require('../../../server').restartServer();
      if (mainWindow) {
        mainWindow.reload();
      }
    } catch (err) {
      dialog.showErrorBox("Restore Failed", err.message || String(err));
    }
  }
};

const initializeMainWindow = (win)=>{
mainWindow = win;
} 

const handleClick = (elementId)=>{
  mainWindow.webContents.send('click-element', elementId);
}

module.exports = {
  showAbout, 
  checkForUpdates, 
  isNewer,
  createBackup,
  restoreBackup,
  getDocs, 
  sendFeedback,
  initializeMainWindow,
  handleClick,
  dbFolderPath,
  uploadsFolderPath,
  saveBackupDialog,
  restoreBackupDialog
 };