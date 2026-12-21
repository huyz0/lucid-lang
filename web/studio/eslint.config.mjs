import { defineConfig } from "eslint/config";
import tseslint from "typescript-eslint";

export default defineConfig({
  files: ["**/*.ts"],
  ignores: ["pkg/**", "dist/**"],
  extends: [tseslint.configs.strictTypeChecked],
  languageOptions: {
    parserOptions: {
      projectService: true,
      tsconfigRootDir: import.meta.dirname,
    },
  },
  rules: {
    "@typescript-eslint/no-unsafe-type-assertion": "error",
    "@typescript-eslint/no-non-null-assertion": "error",
    "@typescript-eslint/no-explicit-any": "error",
    // Numeric labels and SVG coordinates are rendered as strings throughout Studio.
    "@typescript-eslint/restrict-template-expressions": [
      "error",
      {
        allowNumber: true,
        allowAny: false,
        allowBoolean: false,
        allowNullish: false,
        allowRegExp: false,
      },
    ],
    "@typescript-eslint/restrict-plus-operands": [
      "error",
      {
        allowNumberAndString: true,
        allowAny: false,
        allowBoolean: false,
        allowNullish: false,
        allowRegExp: false,
      },
    ],
  },
});
