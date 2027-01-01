// Signs the installer of a version and writes latest.json, by which installed apps find and check it. The release job in
// .github/workflows/build.yml runs this in the folder with the installer and puts both files on the releases page.
//
//   node scripts/update-manifest.mjs <version> <file with the version's section of CHANGELOG.md>
//
// TAURI_SIGNING_PRIVATE_KEY holds the private key. The app knows the public one (plugins.updater in tauri.conf.json).
import { execFileSync } from "node:child_process";
import { readFileSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";

const PROJECT = join(import.meta.dirname, "..");

const [version, notesFile] = process.argv.slice(2);
if (!version || !notesFile) throw new Error("usage: update-manifest.mjs <version> <notes file>");
if (!process.env.TAURI_SIGNING_PRIVATE_KEY) throw new Error("TAURI_SIGNING_PRIVATE_KEY is empty: the secret is missing in the settings of the repository");

const installer = `Depesche-Setup-${version}.exe`;
const tauri = join(PROJECT, "node_modules/@tauri-apps/cli/tauri.js");
execFileSync(process.execPath, [tauri, "signer", "sign", "--app-version", version, resolve(installer)], { stdio: ["ignore", "ignore", "inherit"], env: { TAURI_SIGNING_PRIVATE_KEY_PASSWORD: "", ...process.env } });
const signature = readFileSync(`${installer}.sig`, "utf8").trim();

/** The key's id, which a minisign key and each of its signatures carry after the two letters of the algorithm. */
const keyId = (encoded) => Buffer.from(Buffer.from(encoded, "base64").toString().split("\n")[1], "base64").toString("hex", 2, 10);
const { pubkey, endpoints } = JSON.parse(readFileSync(join(PROJECT, "apps/desktop/tauri.conf.json"), "utf8")).plugins.updater;
if (keyId(signature) !== keyId(pubkey)) throw new Error("the private key does not belong to the public key in tauri.conf.json: no installed app would take this update");

// the app looks into the newest release of the same repository
const [releases] = endpoints[0].split("/latest/download/");
const manifest = {
  version,
  notes: readFileSync(notesFile, "utf8").trim(),
  pub_date: new Date().toISOString(),
  platforms: { "windows-x86_64": { signature, url: `${releases}/download/v${version}/${installer}` } },
};
writeFileSync("latest.json", `${JSON.stringify(manifest, null, 2)}\n`);
