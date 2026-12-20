// Single-file LAN page served directly by phone.rs, with no asset requests.
const fs = require("node:fs");
const ts = require("typescript");
const template = fs.readFileSync("src/mobile.html", "utf8");
const { outputText } = ts.transpileModule(
  fs.readFileSync("src/mobile.ts", "utf8"),
  {
    compilerOptions: {
      target: ts.ScriptTarget.ES2020,
      module: ts.ModuleKind.None,
    },
  },
);
if (!template.includes("<!--APP-->") || /<\/script/i.test(outputText))
  throw new Error("Invalid mobile template");
fs.mkdirSync("dist", { recursive: true });
fs.writeFileSync(
  "dist/mobile.html",
  template.replace("<!--APP-->", () => "<script>\n" + outputText + "</script>"),
);
