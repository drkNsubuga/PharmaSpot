// Saving the network till settings once failed because the code called a function
// that did not exist. Nothing notices that until someone presses the button.
const fs = require("fs");
const path = require("path");
const globals = require("globals");
const { parse } = require("@babel/parser");
const traverse = require("@babel/traverse").default;

const root = path.join(__dirname, "..");
const known = new Set([
  ...Object.keys(globals.node), ...Object.keys(globals.browser), ...Object.keys(globals.builtin),
  "$", "jQuery",
  "printJS", // set by print-js in assets/dist
  "login", // the element with this id in index.html
]);

/** Names a file uses but never declares or assigns. */
function undefinedNames(code) {
  const missing = new Set();
  traverse(parse(code, { sourceType: "script", allowReturnOutsideFunction: true, errorRecovery: true }), {
    Program(program) {
      const assigned = new Set();
      program.traverse({
        AssignmentExpression({ node }) { if (node.left.type === "Identifier") assigned.add(node.left.name); },
        ForXStatement({ node }) { if (node.left.type === "Identifier") assigned.add(node.left.name); },
      });
      for (const name of Object.keys(program.scope.globals)) {
        if (!known.has(name) && !assigned.has(name)) missing.add(name);
      }
    },
  });
  return [...missing];
}

const scripts = (folder) =>
  fs.readdirSync(path.join(root, folder), { recursive: true })
    .filter((file) => String(file).endsWith(".js"))
    .map((file) => path.join(folder, String(file)));

test("the check finds a call to a missing function", () => {
  expect(undefinedNames("function a() { if (isNumeric(1)) b = 2; return b; }")).toEqual(["isNumeric"]);
});

test.each(["server.js", "start.js", "renderer.js", ...scripts("api"), ...scripts("assets/js"), ...scripts("installers")])(
  "%s uses only names that exist",
  (file) => {
    expect(undefinedNames(fs.readFileSync(path.join(root, file), "utf8"))).toEqual([]);
  },
);

test("the screens call only jQuery methods that exist", () => {
  const read = (file) => fs.readFileSync(path.join(root, file), "utf8");
  const screens = [...scripts("assets/js"), "index.html"].map(read).join("\n");
  const own = new Set([...screens.matchAll(/\$\.fn\.(\w+)\s*=/g)].map((m) => m[1]));
  // The bundle holds the plugins, which add methods of their own.
  const libraries = read("node_modules/jquery/dist/jquery.js") + read("assets/dist/js/bundle.min.js");
  const provided = new Set(libraries.match(/\w+/g));
  const called = [...screens.matchAll(/\$\((?:this|"[^"]*"|'[^']*')\)\.(\w+)\(/g)].map((m) => m[1]);
  expect(called.length).toBeGreaterThan(100);
  expect(called.filter((name) => !own.has(name) && !provided.has(name))).toEqual([]);
});
