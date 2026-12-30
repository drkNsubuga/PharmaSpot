module.exports = {
  clearMocks: true,
  testTimeout: 20000, // slow computers need more than 5 seconds to start the API
  testMatch: ["**/tests/**/*.test.js"],
  coverageProvider: "v8",
};
