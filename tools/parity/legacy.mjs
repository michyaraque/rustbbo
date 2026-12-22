import { readFileSync } from "node:fs";
import { join } from "node:path";
import vm from "node:vm";

export function loadClasses(root, files, globals = {}, prelude = "") {
  const context = vm.createContext({ console, Math, Number, String, Array, Map, Object, JSON, __name: (f) => f, ...globals });
  vm.runInContext(prelude, context, { filename: "prelude.js" });
  for (const file of files) vm.runInContext(readFileSync(join(root, file), "utf8"), context, { filename: file });
  return context;
}
