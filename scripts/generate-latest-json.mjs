import fs from 'node:fs';
import path from 'node:path';

function parseArgs(argv) {
  const args = {};
  for (let i = 0; i < argv.length; i += 1) {
    const token = argv[i];
    if (!token.startsWith('--')) {
      throw new Error(`Unexpected positional argument: ${token}`);
    }
    const key = token.slice(2);
    const value = argv[i + 1];
    if (value === undefined || value.startsWith('--')) {
      throw new Error(`Missing value for --${key}`);
    }
    args[key] = value;
    i += 1;
  }
  return args;
}

function isValidSemver(version) {
  return /^\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?(?:\+[0-9A-Za-z.-]+)?$/.test(version);
}

function main() {
  const args = parseArgs(process.argv.slice(2));
  const required = ['version', 'sig', 'installer-name', 'repo', 'out'];
  for (const key of required) {
    if (!args[key] || !args[key].trim()) {
      throw new Error(`Missing required argument: --${key}`);
    }
  }

  const version = args.version.trim().replace(/^v/, '');
  if (!isValidSemver(version)) {
    throw new Error(`Invalid semver version: ${args.version}`);
  }

  const sigPath = path.resolve(args.sig);
  if (!fs.existsSync(sigPath)) {
    throw new Error(`Signature file not found: ${sigPath}`);
  }
  const signature = fs.readFileSync(sigPath, 'utf8').trim();
  if (!signature) {
    throw new Error(`Signature file is empty: ${sigPath}`);
  }

  const installerName = args['installer-name'].trim();
  if (installerName.includes('/') || installerName.includes('\\')) {
    throw new Error(`--installer-name must be a basename, got: ${installerName}`);
  }
  if (!installerName.includes(version)) {
    throw new Error(`Installer name "${installerName}" does not contain version "${version}"`);
  }

  const repo = args.repo.trim();
  if (!/^[A-Za-z0-9_.-]+\/[A-Za-z0-9_.-]+$/.test(repo)) {
    throw new Error(`Invalid repository format (expected owner/repo): ${repo}`);
  }

  const pubDate = args['pub-date'] ? args['pub-date'].trim() : new Date().toISOString();
  if (Number.isNaN(Date.parse(pubDate))) {
    throw new Error(`Invalid --pub-date ISO timestamp: ${pubDate}`);
  }

  const notes = (args.notes ?? `Release v${version}`).trim();
  const tag = `v${version}`;
  const url = `https://github.com/${repo}/releases/download/${tag}/${encodeURIComponent(installerName)}`;

  const payload = {
    version,
    notes,
    pub_date: new Date(pubDate).toISOString(),
    platforms: {
      'windows-x86_64': {
        signature,
        url,
      },
    },
  };

  const outPath = path.resolve(args.out);
  fs.mkdirSync(path.dirname(outPath), { recursive: true });
  fs.writeFileSync(outPath, `${JSON.stringify(payload, null, 2)}\n`, 'utf8');
  console.log(`Generated ${outPath} for ${tag} (${url})`);
}

try {
  main();
} catch (err) {
  console.error(`[generate-latest-json] ${err instanceof Error ? err.message : String(err)}`);
  process.exit(1);
}
