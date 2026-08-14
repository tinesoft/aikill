#!/usr/bin/env node
'use strict';

const { spawnSync } = require('node:child_process');

const PLATFORM_PACKAGES = {
    'darwin-arm64': '@aikill/darwin-arm64',
    'darwin-x64': '@aikill/darwin-x64',
    'linux-x64': '@aikill/linux-x64-gnu',
    'linux-arm64': '@aikill/linux-arm64-gnu',
    'win32-x64': '@aikill/win32-x64-msvc',
};

const key = `${process.platform}-${process.arch}`;
const pkgName = PLATFORM_PACKAGES[key];

if (!pkgName) {
    console.error(`aikill: no prebuilt binary for ${key}.`);
    console.error('Install from source instead: cargo install aikill');
    process.exit(1);
}

let binPath;
try {
    const pkgJsonPath = require.resolve(`${pkgName}/package.json`);
    const pkgDir = pkgJsonPath.slice(0, -'package.json'.length);
    const binName = process.platform === 'win32' ? 'aikill.exe' : 'aikill';
    binPath = `${pkgDir}bin/${binName}`;
} catch {
    console.error(`aikill: platform package "${pkgName}" is not installed.`);
    console.error('Install from source instead: cargo install aikill');
    process.exit(1);
}

const result = spawnSync(binPath, process.argv.slice(2), { stdio: 'inherit' });

if (result.error) {
    console.error(`aikill: failed to launch binary — ${result.error.message}`);
    process.exit(1);
}

process.exit(result.status ?? 1);
