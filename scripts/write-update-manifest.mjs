import { readFileSync, statSync, writeFileSync } from 'node:fs';
import { basename, dirname, join } from 'node:path';

const [repository, version, installer] = process.argv.slice(2);
const stableVersion = /^(?:0|[1-9]\d*)\.(?:0|[1-9]\d*)\.(?:0|[1-9]\d*)$/;
if (!repository || !/^[\w.-]+\/[\w.-]+$/.test(repository) ||
    !version || !stableVersion.test(version) || !installer) {
  throw new Error('Usage: node scripts/write-update-manifest.mjs OWNER/REPO X.Y.Z INSTALLER');
}

const name = `steam-auto-status_${version}_x64-setup.exe`;
if (basename(installer) !== name || statSync(installer).size === 0) {
  throw new Error(`Expected a nonempty installer named ${name}`);
}
const signature = readFileSync(`${installer}.sig`, 'utf8').trim();
if (!signature) {
  throw new Error(`Empty Tauri signature for ${name}`);
}

const manifest = {
  version,
  platforms: {
    'windows-x86_64': {
      url: `https://github.com/${repository}/releases/download/v${version}/${name}`,
      signature,
    },
  },
};
writeFileSync(join(dirname(installer), 'latest.json'), `${JSON.stringify(manifest, null, 2)}\n`);
