#!/usr/bin/env node
import { main } from "../lib/install.js";

process.exitCode = await main(["install", ...process.argv.slice(2)]);
