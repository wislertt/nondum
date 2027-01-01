import assert from "node:assert/strict"
import { spawnSync, type SpawnSyncReturns } from "node:child_process"
import {
    existsSync,
    mkdirSync,
    mkdtempSync,
    readdirSync,
    readFileSync,
    rmSync,
    writeFileSync,
} from "node:fs"
import { tmpdir } from "node:os"
import { basename, join } from "node:path"
import { after, before, describe, test } from "node:test"
import { fileURLToPath } from "node:url"

const PACKAGE_DIR = fileURLToPath(new URL("..", import.meta.url))
const VERSION = "1.2.3-rc.4"

const EXPECTED = [
    { name: "linux-x64", rust: "x86_64-unknown-linux-gnu", libc: ["glibc"] },
    { name: "linux-arm64", rust: "aarch64-unknown-linux-gnu", libc: ["glibc"] },
    { name: "linux-x64-musl", rust: "x86_64-unknown-linux-musl", libc: ["musl"] },
    { name: "linux-arm64-musl", rust: "aarch64-unknown-linux-musl", libc: ["musl"] },
    { name: "darwin-x64", rust: "x86_64-apple-darwin", libc: undefined },
    { name: "darwin-arm64", rust: "aarch64-apple-darwin", libc: undefined },
    { name: "win32-x64", rust: "x86_64-pc-windows-msvc", libc: undefined },
    { name: "win32-arm64", rust: "aarch64-pc-windows-msvc", libc: undefined },
]
const BINARIES = EXPECTED.map(({ rust }) => `nondum-${rust}${rust.includes("windows") ? ".exe" : ""}`)

interface Packed {
    name: string
    version: string
    files: { path: string; mode: number }[]
}

const root = mkdtempSync(join(tmpdir(), "nondum-packages-"))
after(() => rmSync(root, { recursive: true, force: true }))

function writePackages(
    name: string,
    binaries: string[]
): [out: string, result: SpawnSyncReturns<string>] {
    const from = join(root, name, "bin")
    const out = join(root, name, "packages")
    mkdirSync(from, { recursive: true })
    for (const binary of binaries) {
        writeFileSync(join(from, binary), `program ${binary}`)
    }
    const script = join(PACKAGE_DIR, "scripts", "packages.ts")
    const args = [script, "--binaries", from, "--out", out, "--version", VERSION]
    return [out, spawnSync(process.execPath, args, { encoding: "utf8" })]
}

function manifestOf(dir: string): Record<string, unknown> {
    return JSON.parse(readFileSync(join(dir, "package.json"), "utf8")) as Record<string, unknown>
}

describe("the packages of a release", () => {
    let out = ""
    const packed = new Map<string, Packed>()

    before(() => {
        const [dir, result] = writePackages("release", BINARIES)
        assert.equal(result.status, 0, result.stderr)
        out = dir
        const listing = spawnSync(
            "npm",
            ["pack", "--dry-run", "--json", ...readdirSync(out).map((name) => `./${name}`)],
            { cwd: out, encoding: "utf8", shell: process.platform === "win32" }
        )
        assert.equal(listing.status, 0, listing.stderr)
        for (const entry of JSON.parse(listing.stdout) as Packed[]) {
            packed.set(entry.name, entry)
        }
    })

    function filesOf(name: string): string[] | undefined {
        return packed
            .get(name)
            ?.files.map((file) => file.path)
            .sort()
    }

    test("are the main one and one for each platform, all at the same version", () => {
        assert.deepEqual(
            [...packed.values()].map(({ name, version }) => `${name}@${version}`).sort(),
            ["nondum", ...EXPECTED.map(({ name }) => `@wisl/nondum-${name}`)]
                .map((name) => `${name}@${VERSION}`)
                .sort()
        )
    })

    for (const [index, { name, rust, libc }] of EXPECTED.entries()) {
        test(`${name} installs only there, with the program of ${rust}`, () => {
            const dir = join(out, `nondum-${name}`)
            const [os, cpu] = name.split("-")
            const program = os === "win32" ? "nondum.exe" : "nondum"
            const manifest = manifestOf(dir)

            assert.deepEqual(manifest.os, [os])
            assert.deepEqual(manifest.cpu, [cpu])
            assert.deepEqual(manifest.libc, libc)
            assert.equal(readFileSync(join(dir, program), "utf8"), `program ${BINARIES[index]}`)
            assert.deepEqual(
                filesOf(`@wisl/${basename(dir)}`),
                ["LICENSE", program, "package.json"].sort()
            )
            if (process.platform !== "win32") {
                const mode = packed
                    .get(`@wisl/${basename(dir)}`)
                    ?.files.find(({ path }) => path === program)?.mode
                assert.equal((mode ?? 0) & 0o111, 0o111)
            }
        })
    }

    test("the main one holds the launcher and no other code", () => {
        assert.deepEqual(filesOf("nondum"), [
            "LICENSE",
            "README.md",
            "dist/cli.js",
            "dist/platforms.js",
            "package.json",
        ])
        const manifest = manifestOf(join(out, "nondum"))
        assert.deepEqual(manifest.exports, {})
        assert.equal(manifest.main, undefined)
        assert.equal(manifest.types, undefined)
        assert.equal(manifest.dependencies, undefined)
    })

    test("the main one asks for every platform at its own version", () => {
        assert.deepEqual(
            manifestOf(join(out, "nondum")).optionalDependencies,
            Object.fromEntries(EXPECTED.map(({ name }) => [`@wisl/nondum-${name}`, VERSION]))
        )
    })
})

test("one program makes its platform package and the main one, which asks for every platform", () => {
    const [out, result] = writePackages("one-leg", ["nondum-aarch64-apple-darwin"])

    assert.equal(result.status, 0, result.stderr)
    assert.deepEqual(readdirSync(out).sort(), ["nondum", "nondum-darwin-arm64"])
    assert.equal(
        Object.keys(manifestOf(join(out, "nondum")).optionalDependencies as object).length,
        EXPECTED.length
    )
})

test("no program stops it before it writes a package", () => {
    const [out, result] = writePackages("no-program", [])

    assert.equal(result.status, 1)
    assert.match(result.stderr, /no-program/)
    assert.equal(existsSync(out), false)
})
