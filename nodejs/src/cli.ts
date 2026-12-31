#!/usr/bin/env node
import { spawn } from "node:child_process"
import { createRequire } from "node:module"
import { constants } from "node:os"
import { dirname, join } from "node:path"

import { hostLibc, platformTarget } from "./platforms.js"

const SIGNALS = ["SIGINT", "SIGTERM", "SIGHUP"] as const

function fail(message: string): void {
    process.stderr.write(`nondum: ${message}\n`)
    process.exitCode = 1
}

function findProgram(): string {
    const target = platformTarget(process.platform, process.arch, hostLibc())
    if (target === undefined) {
        throw new Error(
            `no npm package for ${process.platform}-${process.arch}. See https://github.com/wislertt/nondum#install`
        )
    }
    let manifest: string
    try {
        manifest = createRequire(import.meta.url).resolve(`${target.packageName}/package.json`)
    } catch {
        throw new Error(
            `the package ${target.packageName} is missing. Install nondum again, with its optional dependencies`
        )
    }
    return join(dirname(manifest), target.binary)
}

function run(program: string): void {
    const child = spawn(program, process.argv.slice(2), { stdio: "inherit" })
    const passOn = (signal: NodeJS.Signals): void => {
        child.kill(signal)
    }
    for (const signal of SIGNALS) {
        process.on(signal, passOn)
    }
    child.on("error", (error) => fail(`cannot run ${program}: ${error.message}`))
    child.on("exit", (code, signal) => {
        if (signal === null) {
            process.exitCode = code ?? 1
            return
        }
        // Node ignores some signals raised on itself, such as SIGPIPE
        process.exitCode = 128 + constants.signals[signal]
        for (const name of SIGNALS) {
            process.off(name, passOn)
        }
        process.kill(process.pid, signal)
    })
}

try {
    run(findProgram())
} catch (error) {
    fail(error instanceof Error ? error.message : String(error))
}
