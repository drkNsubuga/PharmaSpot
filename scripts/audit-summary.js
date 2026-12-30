/**
 * Helpers for .github/workflows/security-autofix.yml. Usage:
 *   node scripts/audit-summary.js shipped <old package-lock.json> <new package-lock.json>
 *       prints "true" when a package that reaches users changed version
 *   node scripts/audit-summary.js report <npm audit --json output>
 *       prints a Markdown list of what is still open, or nothing
 */
const fs = require("fs");
const read = (file) => JSON.parse(fs.readFileSync(file, "utf8"));

/** Versions of everything inside the installed app: runtime packages and Electron. */
function shippedVersions(lock) {
  const versions = {};
  for (const [name, entry] of Object.entries(lock.packages || {})) {
    if (name && (!entry.dev || name === "node_modules/electron")) {
      versions[name] = entry.version;
    }
  }
  return versions;
}

function shippedChanged(oldLock, newLock) {
  const before = shippedVersions(oldLock);
  const after = shippedVersions(newLock);
  const names = new Set([...Object.keys(before), ...Object.keys(after)]);
  return [...names].some((name) => before[name] !== after[name]);
}

function report(audit) {
  const advisories = new Map();
  for (const item of Object.values(audit.vulnerabilities || {})) {
    for (const via of item.via) {
      if (typeof via === "object") advisories.set(via.url, via);
    }
  }
  return [...advisories.values()]
    .map((a) => `- **${a.severity}** \`${a.name}\`: ${a.title} (${a.url})`)
    .sort()
    .join("\n");
}

module.exports = { shippedChanged, report };

if (require.main === module) {
  const [command, ...files] = process.argv.slice(2);
  if (command === "shipped") console.log(shippedChanged(...files.map(read)));
  else if (command === "report") console.log(report(read(files[0])));
  else process.exit(1);
}
