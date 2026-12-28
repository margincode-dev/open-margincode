#!/usr/bin/env node
import { main } from "../lib/install.js";

process.exitCode = await main(process.argv.slice(2));
