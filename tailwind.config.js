/** @type {import('tailwindcss').Config} */
export default {
  content: ["./index.html", "./src/**/*.{js,ts,jsx,tsx}"],
  theme: {
    extend: {
      colors: {
        hextech: {
          bg: "#0a0e17",
          card: "#111827",
          card2: "#161f33",
          border: "#25314d",
          gold: "#c8aa6e",
          goldBright: "#f0e6d2",
          cyan: "#0ac8b9",
        },
      },
    },
  },
  plugins: [],
};
