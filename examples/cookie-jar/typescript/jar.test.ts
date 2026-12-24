import { readFileSync } from "node:fs";
import { forEachTest, parseTests } from "@qedo/trace";
import { it } from "vitest";
import { JarBinding } from "./binding";
import { Jar } from "./jar";

const tests = parseTests(readFileSync("tests.json", "utf8"));
forEachTest(tests, () => new JarBinding(new Jar()), it);
