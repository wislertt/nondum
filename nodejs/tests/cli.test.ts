import assert from "node:assert/strict"
import { type ChildProcess, spawn, spawnSync, type SpawnSyncReturns } from "node:child_process"
import {
    copyFileSync,
    mkdirSync,
    mkdtempSync,
    readFileSync,
    realpathSync,
    rmSync,
    writeFileSync,
} from "node:fs"
import { tmpdir } from "node:os"
import { dirname, join } from "node:path"
import { after, before, describe, test } from "node:test"
import { fileURLToPath } from "node:url"

import { hostLibc, platformTarget } from "../src/platforms.ts"

const PACKAGE_DIR = fileURLToPath(new URL("..", import.meta.url))
const MANIFEST = JSON.parse(readFileSync(join(PACKAGE_DIR, "package.json"), "utf8")) as {
    bin: { nondum: string }
    scripts: Record<string, string>
}
const LAUNCHER = join(PACKAGE_DIR, MANIFEST.bin.nondum)
const POSIX_ONLY = { skip: process.platform === "win32" }

const host = platformTarget(process.platform, process.arch, hostLibc())
if (host === undefined) {
    throw new Error(`no platform package for ${process.platform}-${process.arch}`)
}

const root = realpathSync(mkdtempSync(join(tmpdir(), "nondum-cli-")))
after(() => rmSync(root, { recursive: true, force: true }))

/** A `NODE_PATH` folder with the host's platform package, holding the program `install` writes. */
function platformPackage(name: string, install: (binary: string) => void): string {
    const nodePath = join(root, name)
    const binary = join(nodePath, host!.packageName, host!.binary)
    mkdirSync(dirname(binary), { recursive: true })
    writeFileSync(join(dirname(binary), "package.json"), JSON.stringify({ name: host!.packageName }))
    install(binary)
    return nodePath
}

function run(nodePath: string, args: string[], input = ""): SpawnSyncReturns<string> {
    return spawnSync(process.execPath, [LAUNCHER, ...args], {
        encoding: "utf8",
        input,
        env: { ...process.env, NODE_PATH: nodePath },
    })
}

describe("with a program", () => {
    // Node stands in for nondum: it runs on every system and does what its arguments say
    let program: string
    before(() => {
        program = platformPackage("program", (binary) => copyFileSync(process.execPath, binary))
    })

    test("passes the arguments and both outputs through", () => {
        const code = "console.log(JSON.stringify(process.argv.slice(1))); console.error('to stderr')"
        const args = ["--format", "json", "a b", "", "*.rs"]
        const result = run(program, ["-e", code, "--", ...args])

        assert.equal(result.status, 0, result.stderr)
        assert.deepEqual(JSON.parse(result.stdout), args)
        assert.equal(result.stderr.trim(), "to stderr")
    })

    for (const code of [0, 1, 2, 101]) {
        test(`passes exit code ${code} through`, () => {
            assert.equal(run(program, ["-e", `process.exit(${code})`]).status, code)
        })
    }

    test("passes stdin through", () => {
        const input = "TODO(ana): water the plants\n"

        assert.equal(run(program, ["-e", "process.stdin.pipe(process.stdout)"], input).stdout, input)
    })

    test("ends by the signal that ended the program", POSIX_ONLY, () => {
        const result = run(program, [
            "-e",
            "process.kill(process.pid, 'SIGTERM'); setInterval(() => {}, 1e3)",
        ])

        assert.equal(result.signal, "SIGTERM")
        assert.equal(result.status, null)
    })

    for (const signal of ["SIGINT", "SIGTERM", "SIGHUP"] as const) {
        test(`passes ${signal} on and waits for the program`, POSIX_ONLY, async () => {
            const code = `process.on('${signal}', () => process.exit(7)); setInterval(() => {}, 1e3); console.log('ready')`
            const launcher: ChildProcess = spawn(process.execPath, [LAUNCHER, "-e", code], {
                stdio: ["ignore", "pipe", "inherit"],
                env: { ...process.env, NODE_PATH: program },
            })
            launcher.stdout?.once("data", () => launcher.kill(signal))
            const ended = await new Promise((resolve) => {
                launcher.once("close", (status, by) => resolve({ status, by }))
            })

            assert.deepEqual(ended, { status: 7, by: null })
        })
    }
})

test("names a program that cannot start", POSIX_ONLY, () => {
    let path = ""
    const broken = platformPackage("broken", (binary) => {
        path = binary
        writeFileSync(binary, "", { mode: 0o644 })
    })
    const result = run(broken, ["--version"])

    assert.equal(result.status, 1)
    assert.ok(result.stderr.startsWith(`nondum: cannot run ${path}: `), result.stderr)
})

test("names the platform package that is missing", () => {
    const result = run(join(root, "nothing"), ["--version"])

    assert.equal(result.status, 1)
    assert.ok(result.stderr.startsWith("nondum: "), result.stderr)
    assert.ok(result.stderr.includes(host.packageName), result.stderr)
})

for (const name of ["nondum", "nondum/dist/platforms.js", "nondum/dist/cli.js"]) {
    test(`offers no import of ${name}`, () => {
        // a package can import itself by name, through its own `exports`
        const result = spawnSync(
            process.execPath,
            ["--input-type=module", "-e", `await import("${name}")`],
            {
                cwd: PACKAGE_DIR,
                encoding: "utf8",
            }
        )

        assert.match(result.stderr, /ERR_PACKAGE_PATH_NOT_EXPORTED/)
    })
}

test("runs nothing on install", () => {
    for (const hook of ["preinstall", "install", "postinstall", "prepare"]) {
        assert.equal(MANIFEST.scripts[hook], undefined, hook)
    }
})
