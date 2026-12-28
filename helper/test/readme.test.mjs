import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { test } from "node:test";

const read = (file) => readFile(new URL(`../../${file}`, import.meta.url), "utf8");

// The download buttons name one version, so every release has to update them.
for (const file of ["README.md", "README.en.md"]) {
  test(`${file} downloads the current version`, async () => {
    const { version } = JSON.parse(await read("package.json"));
    const text = await read(file);
    const base = `https://github.com/sangnguyen09/DownAll4K/releases/download/v${version}/DownAll4K_${version}_`;
    const links = new Set(text.match(/https:\/\/github\.com\/\S+?\/releases\/download\/[^)\s]+/g));
    assert.deepEqual([...links].sort(), ["aarch64.dmg", "x64-setup.exe", "x64.dmg"].map((end) => base + end));
    const versions = new Set(text.match(/(?<=DownAll4K_|\/v|Phiên bản |Version )\d+\.\d+\.\d+/g));
    assert.deepEqual([...versions], [version]);
  });
}
