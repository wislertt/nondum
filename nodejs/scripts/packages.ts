import { chmodSync, copyFileSync, cpSync, mkdirSync, readFileSync, writeFileSync } from "node:fs"
import { join } from "node:path"
import { fileURLToPath } from "node:url"
import { parseArgs } from "node:util"

import { PLATFORM_TARGETS, type PlatformTarget } from "../src/platforms.ts"

const PACKAGE_DIR = fileURLToPath(new URL("..", import.meta.url))
const REPO_ROOT = join(PACKAGE_DIR, "..")

interface Release {
    readonly binaries: string
    readonly out: string
    readonly version: string
}

function writePackage(dir: string, manifest: Record<string, unknown>): void {
    mkdirSync(dir, { recursive: true })
    writeFileSync(join(dir, "package.json"), `${JSON.stringify(manifest, null, 4)}\n`)
    copyFileSync(join(REPO_ROOT, "LICENSE"), join(dir, "LICENSE"))
}

function writePlatformPackage(
    target: PlatformTarget,
    { license, repository }: Record<string, unknown>,
    { binaries, out, version }: Release
): void {
    const dir = join(out, target.packageName.replace("@wisl/", ""))
    writePackage(dir, {
        name: target.packageName,
        version,
        description: `The nondum program for ${target.rustTarget}, installed by the nondum package.`,
        license,
        repository,
        os: [target.os],
        cpu: [target.cpu],
        ...(target.libc === undefined ? {} : { libc: [target.libc] }),
        files: [target.binary],
        preferUnplugged: true,
    })
    const binary = join(dir, target.binary)
    const suffix = target.os === "win32" ? ".exe" : ""
    copyFileSync(join(binaries, `nondum-${target.rustTarget}${suffix}`), binary)
    chmodSync(binary, 0o755)
}

function writeMainPackage(manifest: Record<string, unknown>, { out, version }: Release): void {
    const dir = join(out, "nondum")
    const optionalDependencies = Object.fromEntries(
        PLATFORM_TARGETS.map(({ packageName }) => [packageName, version])
    )
    writePackage(dir, { ...manifest, version, optionalDependencies })
    copyFileSync(join(REPO_ROOT, "README.md"), join(dir, "README.md"))
    cpSync(join(PACKAGE_DIR, "dist"), join(dir, "dist"), { recursive: true })
}

const { binaries, out, version } = parseArgs({
    options: { binaries: { type: "string" }, out: { type: "string" }, version: { type: "string" } },
}).values
if (!binaries || !out || !version) {
    throw new Error("--binaries, --out and --version are required")
}
const release = { binaries, out, version }
const manifest = JSON.parse(readFileSync(join(PACKAGE_DIR, "package.json"), "utf8")) as Record<
    string,
    unknown
>
for (const target of PLATFORM_TARGETS) {
    writePlatformPackage(target, manifest, release)
}
writeMainPackage(manifest, release)
