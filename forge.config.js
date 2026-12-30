const fs = require('fs');
const path = require('path');
const { execFileSync } = require('child_process');
const glob = require('glob');
const pkg = require("./package.json");

module.exports = {
  packagerConfig: {
    icon: 'assets/images/icon.ico', // Windows icon
    asar: true,
    ignore: [
      'gulpfile\\.js',
      '\\.git.*',
      'TODO',
      'notes\\.txt',
      'forge\\.config\\.js',
      'tests',
      '^/scripts($|/)',
      'jest\\.config\\.js',
    ],
  },
  rebuildConfig: {},
  makers: [
    // Generic zip archive
    { name: '@electron-forge/maker-zip' },

  // Windows
  { name: '@electron-forge/maker-squirrel', config: {} },
  { name: '@electron-forge/maker-wix', config: { language: 1033, manufacturer: pkg.author} },
  // { name: '@electron-forge/maker-appx', config: {} },

  // Linux
  { name: '@electron-forge/maker-deb', config: {} },
  { name: '@electron-forge/maker-rpm', config: {} },
  // { name: '@electron-forge/maker-snap', config: {} },

  // macOS
  { name: '@electron-forge/maker-dmg', config: { format: 'ULFO' } },
  // { name: '@electron-forge/maker-pkg', config: {} }
  ],

  publishers: [
    {
      name: '@electron-forge/publisher-github',
      config: {
        repository: {
          owner: 'drkNsubuga',
          name: 'PharmaSpot',
          draft: true,
        },
      },
    },
  ],

  // Fix issue with packaging Linux apps (node_gyp_bins)
  hooks: {
    // Packaging changes the app after Electron signed it, and macOS calls an app with a
    // broken signature "damaged". This repairs it without needing an Apple account.
    postPackage(config, { platform, outputPaths }) {
      if (platform !== 'darwin' || process.platform !== 'darwin') return;
      for (const folder of outputPaths) {
        const app = path.join(folder, `${pkg.productName}.app`);
        execFileSync('codesign', ['--force', '--deep', '--sign', '-', app], { stdio: 'inherit' });
      }
    },
    packageAfterPrune(config, buildPath) {
      if (process.platform === 'linux') {
        const dirs = glob.sync(
          path.join(buildPath, 'node_modules/**/node_gyp_bins'),
          {
            onlyDirectories: true,
          }
        );

        for (const directory of dirs) {
          fs.rmdirSync(directory, { recursive: true, force: true });
        }
      }
    },
  },
};
