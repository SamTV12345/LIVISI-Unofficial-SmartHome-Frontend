/** @type {import('tailwindcss').Config} */
module.exports = {
    darkMode: ["class"],
    content: [
        "./src/**/*.{js,jsx,ts,tsx}",
    ],
    theme: {
        container: {
            center: true,
            padding: "2rem",
            screens: {
                "2xl": "1400px",
            },
        },
        extend: {
            // The names the shadcn components use, on the colours of src/index.css.
            colors: {
                border: "var(--line)",
                input: "var(--line-strong)",
                ring: "var(--brand-text)",
                background: "var(--surface)",
                foreground: "var(--ink)",
                primary: {DEFAULT: "var(--brand)", foreground: "var(--brand-ink)"},
                secondary: {DEFAULT: "var(--surface-soft)", foreground: "var(--ink)"},
                destructive: {DEFAULT: "var(--alarm-text)", foreground: "var(--surface)"},
                muted: {DEFAULT: "var(--surface-soft)", foreground: "var(--ink-soft)"},
                accent: {DEFAULT: "var(--surface-soft)", foreground: "var(--ink)"},
            },
            borderRadius: {
                lg: `var(--radius)`,
                md: `calc(var(--radius) - 2px)`,
                sm: "calc(var(--radius) - 4px)",
            },
            keyframes: {
                "accordion-down": {
                    from: { height: 0 },
                    to: { height: "var(--radix-accordion-content-height)" },
                },
                "accordion-up": {
                    from: { height: "var(--radix-accordion-content-height)" },
                    to: { height: 0 },
                },
            },
            animation: {
                "accordion-down": "accordion-down 0.2s ease-out",
                "accordion-up": "accordion-up 0.2s ease-out",
            },

        },
    },
    plugins: [require("tailwindcss-animate")],
}
