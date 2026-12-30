const { shippedChanged, report } = require("../scripts/audit-summary");

const lock = (runtime, dev, electron) => ({
  packages: {
    "": { version: "1.6.0" },
    "node_modules/express": { version: runtime },
    "node_modules/jest": { version: dev, dev: true },
    "node_modules/electron": { version: electron, dev: true },
  },
});

test("a release is needed only when something users receive changed", () => {
  expect(shippedChanged(lock("1", "1", "1"), lock("1", "2", "1"))).toBe(false);
  expect(shippedChanged(lock("1", "1", "1"), lock("2", "1", "1"))).toBe(true);
  expect(shippedChanged(lock("1", "1", "1"), lock("1", "1", "2"))).toBe(true);
});

test("the report lists each advisory once", () => {
  const advisory = { severity: "high", name: "tar", title: "Bad", url: "https://x/1" };
  const audit = { vulnerabilities: { tar: { via: [advisory] }, a: { via: ["tar"] }, b: { via: [advisory] } } };
  expect(report(audit)).toBe("- **high** `tar`: Bad (https://x/1)");
  expect(report({ vulnerabilities: {} })).toBe("");
});
