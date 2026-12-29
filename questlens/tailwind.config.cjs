/** @type {import('tailwindcss').Config} */
module.exports = {
  content: ["./src/modgame/**/*.{ts,tsx}"],
  important: ".modgame-root",
  corePlugins: {
    preflight: false,
  },
  theme: {
    extend: {},
  },
  plugins: [],
};
