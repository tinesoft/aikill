#!/usr/bin/env node
// Publishes aikill's npm packages: one per-platform package per release
// build-matrix target, built from the binary archives already uploaded as
// CI artifacts, plus the main `aikill` shim package (packages/aikill), all at the
// release version. Run from the workspace root with RELEASE_TAG and
// (optionally) ARTIFACTS_DIR set — see the npm-publish job in
// .github/workflows/release.yml.

import { execFileSync } from 'node:child_process';
import {
    cpSync,
    mkdirSync,
    mkdtempSync,
    readFileSync,
    readdirSync,
    writeFileSync,
} from 'node:fs';
import { tmpdir } from 'node:os';
import path from 'node:path';

const RELEASE_TAG = process.env.RELEASE_TAG ?? '';
const VERSION = RELEASE_TAG.replace(/^v/, '');
const ARTIFACTS_DIR = process.env.ARTIFACTS_DIR ?? 'dist/artifacts';

if (!VERSION) {
    console.error(
        'npm-publish: RELEASE_TAG env var is required (e.g. "v0.2.0")',
    );
    process.exit(1);
}

const PLATFORMS = [
    {
        name: '@aikill/darwin-arm64',
        os: 'darwin',
        cpu: 'arm64',
        target: 'aarch64-apple-darwin',
    },
    {
        name: '@aikill/darwin-x64',
        os: 'darwin',
        cpu: 'x64',
        target: 'x86_64-apple-darwin',
    },
    {
        name: '@aikill/linux-x64-gnu',
        os: 'linux',
        cpu: 'x64',
        target: 'x86_64-unknown-linux-gnu',
    },
    {
        name: '@aikill/linux-arm64-gnu',
        os: 'linux',
        cpu: 'arm64',
        target: 'aarch64-unknown-linux-gnu',
    },
    {
        name: '@aikill/win32-x64-msvc',
        os: 'win32',
        cpu: 'x64',
        target: 'x86_64-pc-windows-msvc',
    },
];

function findArchive(target) {
    const prefix = `aikill-v${VERSION}-${target}`;
    // The Windows target also produces an MSI installer under this same
    // prefix (aikill-v<version>-x86_64-pc-windows-msvc.msi) — match the
    // binary archive's extension exactly so that never gets picked instead.
    const match = readdirSync(ARTIFACTS_DIR).find(
        (f) =>
            f.startsWith(prefix) &&
            (f.endsWith('.tar.gz') || f.endsWith('.zip')),
    );
    if (!match) {
        throw new Error(
            `no build artifact found for ${target} (expected ${prefix}.{tar.gz,zip} in ${ARTIFACTS_DIR})`,
        );
    }
    return path.join(ARTIFACTS_DIR, match);
}

function extract(archivePath, destDir) {
    mkdirSync(destDir, { recursive: true });
    if (archivePath.endsWith('.zip')) {
        execFileSync('unzip', ['-q', archivePath, '-d', destDir]);
    } else {
        execFileSync('tar', ['xzf', archivePath, '-C', destDir]);
    }
    // Both archive layouts stage a single `aikill-v<version>-<target>/` dir.
    const [staged] = readdirSync(destDir);
    return path.join(destDir, staged);
}

function publishPlatformPackage(platform) {
    const archive = findArchive(platform.target);
    // The scoped name's `/` would make mkdtemp look for a missing
    // `@aikill/` parent dir, so flatten it for the temp-dir prefix.
    const work = mkdtempSync(
        path.join(tmpdir(), `${platform.name.replace(/[@/]/g, '_')}-`),
    );
    const staged = extract(archive, work);

    const pkgDir = path.join(work, 'pkg');
    const binDir = path.join(pkgDir, 'bin');
    mkdirSync(binDir, { recursive: true });

    const binName = platform.os === 'win32' ? 'aikill.exe' : 'aikill';
    cpSync(path.join(staged, binName), path.join(binDir, binName));

    writeFileSync(
        path.join(pkgDir, 'package.json'),
        JSON.stringify(
            {
                name: platform.name,
                version: VERSION,
                description: `aikill prebuilt binary for ${platform.os}/${platform.cpu}`,
                license: 'MIT',
                os: [platform.os],
                cpu: [platform.cpu],
                files: ['bin'],
                // Scoped packages default to private on npm; this must be
                // public so `npm install aikill` can resolve it.
                publishConfig: { access: 'public' },
            },
            null,
            2,
        ) + '\n',
    );

    console.log(`» publishing ${platform.name}@${VERSION}`);
    execFileSync('npm', ['publish', pkgDir], { stdio: 'inherit' });
}

function publishMainPackage() {
    const work = mkdtempSync(path.join(tmpdir(), 'aikill-main-'));
    cpSync('packages/aikill', work, { recursive: true });

    const pkgJsonPath = path.join(work, 'package.json');
    const pkgJson = JSON.parse(readFileSync(pkgJsonPath, 'utf8'));
    pkgJson.version = VERSION;
    for (const platform of PLATFORMS) {
        pkgJson.optionalDependencies[platform.name] = VERSION;
    }
    writeFileSync(pkgJsonPath, JSON.stringify(pkgJson, null, 2) + '\n');

    console.log(`» publishing aikill@${VERSION}`);
    execFileSync('npm', ['publish', work], { stdio: 'inherit' });
}

for (const platform of PLATFORMS) {
    publishPlatformPackage(platform);
}
publishMainPackage();
